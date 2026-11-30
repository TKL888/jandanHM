import { CommentItem } from '../common/Models';
import { JandanApi } from '../common/Bridge';
import { AppColors, appColors } from '../common/Theme';
import { countText, errorMessage, toast } from '../common/Utils';
import { CachedImage } from './CachedImage';

const OO_COLOR: string = '#FF2E9E44';
const XX_COLOR: string = '#FFD8433E';

@Component
export struct CommentCard {
  @Prop comment: CommentItem = {
    id: '', author: '', date: '', text: '', images: [], avatar: '',
    likes: 0, dislikes: 0, subCount: 0, location: ''
  };
  /** '' hides the vote buttons; 'comment' | 'tucao' enables OO/XX voting. */
  @Prop voteDataType: string = '';
  @StorageLink('isDark') isDark: boolean = false;
  @State ooDelta: number = 0;
  @State xxDelta: number = 0;
  @State ooVoted: boolean = false;
  @State xxVoted: boolean = false;
  @State voteBusy: boolean = false;
  onOpenImage: (urls: string[], index: number) => void = () => {};

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private castVote(likeType: string): void {
    if (this.voteBusy || this.voteDataType.length === 0 || this.comment.id.length === 0) {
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
    JandanApi.vote(this.comment.id, likeType, this.voteDataType)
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
      Row() {
        Text(this.comment.author.length > 0 ? this.comment.author : '蛋友')
          .fontSize(14)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .layoutWeight(1)
        Text(this.comment.date)
          .fontSize(11)
          .fontColor(this.colors().subText)
      }
      .width('100%')

      if (this.comment.text.length > 0) {
        Text(this.comment.text)
          .fontSize(15)
          .fontColor(this.colors().text)
          .lineHeight(22)
          .margin({ top: 8 })
          .width('100%')
      }

      if (this.comment.images.length > 0) {
        Row() {
          ForEach(this.comment.images, (url: string, index: number) => {
            CachedImage({
              url: url,
              onOpen: () => this.onOpenImage(this.comment.images, index)
            })
              .width(90)
              .height(90)
              .margin({ right: 8 })
          }, (url: string, index: number) => url + index)
        }
        .margin({ top: 8 })
        .width('100%')
      }

      Row() {
        if (this.voteDataType.length > 0) {
          Text('OO ' + countText(Math.max(0, this.comment.likes + this.ooDelta)))
            .fontSize(11)
            .fontColor(Color.White)
            .backgroundColor(this.ooVoted ? OO_COLOR : this.colors().chip)
            .borderRadius(10)
            .padding({ left: 8, right: 8, top: 2, bottom: 2 })
            .onClick(() => this.castVote('pos'))
          Text('XX ' + countText(Math.max(0, this.comment.dislikes + this.xxDelta)))
            .fontSize(11)
            .fontColor(Color.White)
            .backgroundColor(this.xxVoted ? XX_COLOR : this.colors().chip)
            .borderRadius(10)
            .padding({ left: 8, right: 8, top: 2, bottom: 2 })
            .margin({ left: 6 })
            .onClick(() => this.castVote('neg'))
        } else {
          Text('赞 ' + countText(this.comment.likes) + '   踩 ' + countText(this.comment.dislikes))
            .fontSize(12)
            .fontColor(this.colors().subText)
        }
        Blank()
        Text(this.comment.location.length > 0 ? this.comment.location : '')
          .fontSize(11)
          .fontColor(this.colors().subText)
      }
      .width('100%')
      .margin({ top: 8 })
    }
    .width('100%')
    .padding({ top: 12, bottom: 12 })
    .border({ width: { bottom: 1 }, color: this.colors().divider })
  }
}
