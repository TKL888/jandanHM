import { emptyFeedItem, FeedItem } from '../common/Models';
import { AppColors, appColors, CARD_RADIUS } from '../common/Theme';
import { countText, errorMessage, toast } from '../common/Utils';
import { JandanApi } from '../common/Bridge';
import { CachedImage } from './CachedImage';

// Classic jandan OO/XX capsule colors; readable in both light and dark themes.
const OO_COLOR: string = '#FF2E9E44';
const XX_COLOR: string = '#FFD8433E';

@Component
export struct FeedCard {
  @Prop item: FeedItem = emptyFeedItem();
  @Prop favorite: boolean = false;
  @StorageLink('isDark') isDark: boolean = false;
  // Optimistic OO/XX state: deltas roll back when the vote request fails.
  @State ooDelta: number = 0;
  @State xxDelta: number = 0;
  @State ooVoted: boolean = false;
  @State xxVoted: boolean = false;
  @State voteBusy: boolean = false;
  onOpen: () => void = () => {};
  onToggleFavorite: () => void = () => {};
  onOpenImage: (urls: string[], index: number) => void = () => {};

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private castVote(likeType: string): void {
    if (this.voteBusy || this.item.commentId.length === 0) {
      return;
    }
    if (this.ooVoted || this.xxVoted) {
      toast('你已经投过票了');
      return;
    }
    this.voteBusy = true;
    if (likeType === 'pos') {
      this.ooDelta += 1;
      this.ooVoted = true;
    } else {
      this.xxDelta += 1;
      this.xxVoted = true;
    }
    JandanApi.vote(this.item.commentId, likeType, 'comment')
      .then(() => {
        this.voteBusy = false;
      })
      .catch((e: Object) => {
        if (likeType === 'pos') {
          this.ooDelta -= 1;
          this.ooVoted = false;
        } else {
          this.xxDelta -= 1;
          this.xxVoted = false;
        }
        this.voteBusy = false;
        toast(errorMessage(e));
      });
  }

  build() {
    Column() {
      // Only the content area opens the detail page; the favorite button has
      // its own click target, so no event propagation hacks are needed.
      Column() {
        Text(this.item.title)
          .fontSize(17)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .width('100%')

        if (this.item.summary.length > 0) {
          Text(this.item.summary)
            .fontSize(13)
            .fontColor(this.colors().subText)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .margin({ top: 6 })
            .width('100%')
        }

        if (this.item.tags.length > 0) {
          Row() {
            ForEach(this.item.tags, (tag: string) => {
              Text(tag)
                .fontSize(11)
                .fontColor(this.colors().accent)
                .backgroundColor(this.colors().chip)
                .borderRadius(10)
                .padding({ left: 8, right: 8, top: 3, bottom: 3 })
                .margin({ right: 6 })
            }, (tag: string) => tag)
          }
          .margin({ top: 10 })
          .width('100%')
        }

        if (this.item.topComment.length > 0) {
          Text('热评：' + this.item.topComment)
            .fontSize(12)
            .fontColor(this.colors().subText)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .backgroundColor(this.colors().chip)
            .borderRadius(8)
            .padding(8)
            .margin({ top: 10 })
            .width('100%')
        }
      }
      .width('100%')
      .onClick(() => this.onOpen())

      // Independent click target: opens the image viewer instead of detail.
      if (this.item.thumbnail.length > 0) {
        CachedImage({
          url: this.item.thumbnail,
          onOpen: () => this.onOpenImage(this.item.images, 0)
        })
          .width('100%')
          .height(190)
          .margin({ top: 10 })
      }

      // OO/XX vote row, classic jandan style, only for comment-backed posts
      // (无聊图/女装/树洞); the 吐槽 count opens the tucao list in detail.
      if (this.item.commentKind === 'tucao') {
        Row() {
          Text('OO ' + countText(Math.max(0, this.item.likes + this.ooDelta)))
            .fontSize(12)
            .fontColor(Color.White)
            .backgroundColor(this.ooVoted ? OO_COLOR : this.colors().chip)
            .borderRadius(12)
            .padding({ left: 10, right: 10, top: 4, bottom: 4 })
            .onClick(() => this.castVote('pos'))
          Text('XX ' + countText(Math.max(0, this.item.dislikes + this.xxDelta)))
            .fontSize(12)
            .fontColor(Color.White)
            .backgroundColor(this.xxVoted ? XX_COLOR : this.colors().chip)
            .borderRadius(12)
            .padding({ left: 10, right: 10, top: 4, bottom: 4 })
            .margin({ left: 8 })
            .onClick(() => this.castVote('neg'))
          Blank()
          Text('吐槽 ' + countText(this.item.commentCount))
            .fontSize(12)
            .fontColor(this.colors().accent)
            .padding({ left: 8, right: 8, top: 4, bottom: 4 })
            .onClick(() => this.onOpen())
        }
        .width('100%')
        .margin({ top: 10 })
      }

      Row() {
        Text(this.item.author.length > 0 ? this.item.author : '煎蛋')
          .fontSize(12)
          .fontColor(this.colors().subText)
        Text(this.item.date)
          .fontSize(12)
          .fontColor(this.colors().subText)
          .margin({ left: 10 })
        if (this.item.commentKind !== 'tucao') {
          Text('评论 ' + countText(this.item.commentCount))
            .fontSize(12)
            .fontColor(this.colors().subText)
            .margin({ left: 10 })
        }
        Blank()
        Text(this.favorite ? '已收藏' : '收藏')
          .fontSize(12)
          .fontColor(this.favorite ? this.colors().accent : this.colors().subText)
          .padding({ left: 8, right: 8, top: 4, bottom: 4 })
          .onClick(() => this.onToggleFavorite())
      }
      .width('100%')
      .margin({ top: 10 })
    }
    .width('100%')
    .padding(14)
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }
}
