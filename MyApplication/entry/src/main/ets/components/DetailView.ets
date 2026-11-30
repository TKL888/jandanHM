import { JandanApi } from '../common/Bridge';
import {
  ArticleDetail, CommentItem, CommentPage, ContainsResult, ContentBlock,
  emptyArticleDetail, emptyFeedItem, emptyUserInfo, FeedItem, ToggleResult, UserInfo
} from '../common/Models';
import { AppColors, appColors } from '../common/Theme';
import {
  errorMessage, LOAD_EMPTY, LOAD_ERROR, LOAD_IDLE, LOAD_LOADING, toast
} from '../common/Utils';
import { CachedImage } from './CachedImage';
import { CommentCard } from './CommentCard';
import { StateView } from './StateView';

@Component
export struct DetailView {
  @Prop item: FeedItem = emptyFeedItem();
  @Prop user: UserInfo = emptyUserInfo();
  @State detail: ArticleDetail = emptyArticleDetail();
  @State comments: CommentItem[] = [];
  @State loadState: number = LOAD_LOADING;
  @State commentState: number = LOAD_LOADING;
  @State errorMsg: string = '';
  @State commentNote: string = '';
  @State commentPage: number = -1;
  @State hasMoreComments: boolean = false;
  @State favorite: boolean = false;
  @State tucaoText: string = '';
  @State tucaoBusy: boolean = false;
  @StorageLink('isDark') isDark: boolean = false;
  onOpenViewer: (urls: string[], index: number) => void = () => {};
  onOpenWeb: () => void = () => {};
  onOpenLogin: () => void = () => {};

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private defaultCommentPage(): number {
    return this.item.commentKind === 'tucao' ? 1 : 0;
  }

  private loadDetail(): void {
    this.loadState = LOAD_LOADING;
    JandanApi.detail(this.item)
      .then((value: ArticleDetail) => {
        this.detail = value;
        this.loadState = LOAD_IDLE;
      })
      .catch((e: Object) => {
        this.errorMsg = errorMessage(e);
        this.loadState = LOAD_ERROR;
      });
  }

  private loadComments(page: number): void {
    if (this.item.commentId.length === 0) {
      this.commentState = LOAD_EMPTY;
      this.commentNote = '暂无评论';
      return;
    }
    if (page === this.defaultCommentPage()) {
      this.commentState = LOAD_LOADING;
    }
    JandanApi.comments(this.item.commentId, this.item.commentKind, page)
      .then((value: CommentPage) => {
        this.comments = page === this.defaultCommentPage()
          ? value.items
          : this.comments.concat(value.items);
        this.commentPage = value.nextPage;
        this.hasMoreComments = value.hasMore;
        this.commentNote = value.note;
        this.commentState = this.comments.length === 0 ? LOAD_EMPTY : LOAD_IDLE;
      })
      .catch((e: Object) => {
        if (this.comments.length === 0) {
          this.commentNote = errorMessage(e);
          this.commentState = LOAD_EMPTY;
        } else {
          toast('评论加载失败');
        }
      });
  }

  private toggleFavorite(): void {
    JandanApi.favoritesToggle(this.item)
      .then((value: ToggleResult) => {
        this.favorite = value.favorite;
        toast(this.favorite ? '已加入收藏' : '已取消收藏');
      })
      .catch((e: Object) => toast(errorMessage(e)));
  }

  private submitTucao(): void {
    const content: string = this.tucaoText.trim();
    if (content.length === 0) {
      toast('吐槽内容不能为空');
      return;
    }
    if (this.tucaoBusy || this.item.commentId.length === 0) {
      return;
    }
    this.tucaoBusy = true;
    JandanApi.tucaoCreate(this.item.commentId, content)
      .then(() => {
        this.tucaoText = '';
        this.tucaoBusy = false;
        toast('吐槽发布成功，请等待审核');
      })
      .catch((e: Object) => {
        this.tucaoBusy = false;
        toast(errorMessage(e));
      });
  }

  private openViewer(url: string): void {
    const index = this.detail.images.indexOf(url);
    this.onOpenViewer(this.detail.images, index < 0 ? 0 : index);
  }

  aboutToAppear(): void {
    this.loadDetail();
    this.loadComments(this.defaultCommentPage());
    JandanApi.favoritesContains(this.item.id)
      .then((value: ContainsResult) => { this.favorite = value.favorite; })
      .catch(() => {});
  }

  @Builder
  private blockView(block: ContentBlock, index: number) {
    if (block.kind === 'image') {
      CachedImage({
        url: block.url,
        onOpen: () => this.openViewer(block.url)
      })
        .width('100%')
        .height(240)
        .margin({ top: 12, bottom: 12 })
    } else if (block.kind === 'heading') {
      Text(block.text)
        .fontSize(18)
        .fontWeight(FontWeight.Bold)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ top: 14, bottom: 6 })
    } else if (block.kind === 'quote') {
      Column() {
        Text(block.text)
          .fontSize(14)
          .fontColor(this.colors().subText)
          .lineHeight(21)
          .width('100%')
      }
      .width('100%')
      .padding(12)
      .backgroundColor(this.colors().chip)
      .borderRadius(8)
      .margin({ top: 10, bottom: 10 })
    } else {
      Text(block.text)
        .fontSize(16)
        .fontColor(this.colors().text)
        .lineHeight(25)
        .width('100%')
        .margin({ top: 8 })
    }
  }

  @Builder
  private tucaoComposer() {
    // The tucao endpoint requires a logged-in member session.
    if (this.item.commentKind === 'tucao' && this.item.commentId.length > 0) {
      if (this.user.id <= 0) {
        Row() {
          Text('登录后即可发布吐槽')
            .fontSize(13)
            .fontColor(this.colors().subText)
            .layoutWeight(1)
          Button('去登录')
            .fontSize(13)
            .height(32)
            .backgroundColor(this.colors().accent)
            .onClick(() => this.onOpenLogin())
        }
        .width('100%')
        .padding({ top: 10, bottom: 10 })
      } else {
        Row() {
          TextInput({ text: this.tucaoText, placeholder: '发布吐槽（不超过 2000 字）' })
            .fontSize(14)
            .layoutWeight(1)
            .maxLength(2000)
            .backgroundColor(this.colors().chip)
            .onChange((value: string) => {
              this.tucaoText = value;
            })
          Button(this.tucaoBusy ? '发布中' : '发布')
            .fontSize(14)
            .height(40)
            .margin({ left: 8 })
            .backgroundColor(this.colors().accent)
            .enabled(!this.tucaoBusy)
            .onClick(() => this.submitTucao())
        }
        .width('100%')
        .padding({ top: 10, bottom: 10 })
      }
    }
  }

  build() {
    Column() {
      if (this.loadState === LOAD_LOADING) {
        StateView({ state: LOAD_LOADING })
      } else if (this.loadState === LOAD_ERROR) {
        StateView({
          state: LOAD_ERROR,
          message: this.errorMsg,
          webHint: this.item.url.length > 0 ? '用网页打开' : '',
          onRetry: () => this.loadDetail(),
          onOpenWeb: () => this.onOpenWeb()
        })
      } else {
        Scroll() {
          Column() {
            Text(this.detail.title)
              .fontSize(21)
              .fontWeight(FontWeight.Bold)
              .fontColor(this.colors().text)
              .width('100%')

            Row() {
              Text(this.detail.author.length > 0 ? this.detail.author : '煎蛋')
                .fontSize(12)
                .fontColor(this.colors().subText)
              if (this.detail.date.length > 0) {
                Text(this.detail.date)
                  .fontSize(12)
                  .fontColor(this.colors().subText)
                  .margin({ left: 10 })
              }
              Blank()
              Text(this.favorite ? '已收藏' : '收藏')
                .fontSize(13)
                .fontColor(this.favorite ? this.colors().accent : this.colors().subText)
                .padding({ left: 12, right: 12, top: 6, bottom: 6 })
                .backgroundColor(this.colors().chip)
                .borderRadius(14)
                .onClick(() => this.toggleFavorite())
            }
            .width('100%')
            .margin({ top: 12 })

            ForEach(this.detail.blocks, (block: ContentBlock, index: number) => {
              this.blockView(block, index)
            }, (block: ContentBlock, index: number) => index.toString() + block.kind)

            Divider().color(this.colors().divider).margin({ top: 18, bottom: 8 })

            Text((this.item.commentKind === 'tucao' ? '吐槽 ' : '评论 ') + this.item.commentCount.toString())
              .fontSize(16)
              .fontWeight(FontWeight.Medium)
              .fontColor(this.colors().text)
              .width('100%')
              .margin({ bottom: 6 })

            if (this.commentState === LOAD_LOADING) {
              LoadingProgress().width(28).height(28).color(this.colors().accent).margin(12)
            } else if (this.commentState === LOAD_EMPTY) {
              Text(this.commentNote.length > 0 ? this.commentNote : '暂无评论')
                .fontSize(13)
                .fontColor(this.colors().subText)
                .padding(16)
                .width('100%')
            } else {
              ForEach(this.comments, (comment: CommentItem, index: number) => {
                CommentCard({
                  comment: comment,
                  voteDataType: this.item.commentKind === 'tucao' ? 'tucao' : 'comment',
                  onOpenImage: (urls: string[], imageIndex: number) => {
                    this.onOpenViewer(urls, imageIndex);
                  }
                })
              }, (comment: CommentItem, index: number) => comment.id + index.toString())
            }

            if (this.hasMoreComments && this.commentPage >= 0) {
              Text('加载更多评论')
                .fontSize(14)
                .fontColor(this.colors().accent)
                .padding(12)
                .onClick(() => this.loadComments(this.commentPage))
            } else if (this.commentNote.length > 0 && this.comments.length > 0) {
              Text(this.commentNote)
                .fontSize(12)
                .fontColor(this.colors().subText)
                .padding(12)
            }
          }
          .width('100%')
          .padding({ left: 16, right: 16, top: 16, bottom: 32 })
        }
        .layoutWeight(1)
        .scrollBar(BarState.Off)

        // Tucao composer pinned below the scroll area (tucao posts only).
        this.tucaoComposer()
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.colors().bg)
  }
}
