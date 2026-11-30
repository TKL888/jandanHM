import { common } from '@kit.AbilityKit';
import { JandanApi } from '../common/Bridge';
import { ImageResult } from '../common/Models';
import { SAVE_SAVED, saveImageToGallery, shareImage } from '../common/MediaActions';
import { errorMessage, toast } from '../common/Utils';
import { CachedImage } from './CachedImage';

/** Full-screen, swipeable viewer. Full-size images are fetched by the Rust core. */
@Component
export struct ImageViewer {
  @Prop urls: string[] = [];
  @Prop index: number = 0;
  @State currentIndex: number = 0;
  @State actionBusy: boolean = false;
  onClose: () => void = () => {};

  aboutToAppear(): void {
    this.currentIndex = this.index;
  }

  private currentUrl(): string {
    if (this.currentIndex >= 0 && this.currentIndex < this.urls.length) {
      return this.urls[this.currentIndex];
    }
    return '';
  }

  /** The Rust image cache is keyed by URL, so this is an instant cache hit. */
  private async currentImageFile(): Promise<string> {
    const url: string = this.currentUrl();
    if (url.length === 0) {
      throw new Error('当前没有可操作的图片');
    }
    const result: ImageResult = await JandanApi.image(url, true);
    return result.path;
  }

  private saveCurrentImage(): void {
    if (this.actionBusy) {
      return;
    }
    this.actionBusy = true;
    this.currentImageFile()
      .then((path: string) => {
        const context = getContext(this) as common.UIAbilityContext;
        return saveImageToGallery(context, path);
      })
      .then((outcome: string) => {
        if (outcome === SAVE_SAVED) {
          toast('已保存到图库');
        }
      })
      .catch((e: Object) => toast('保存失败：' + errorMessage(e)))
      .finally(() => {
        this.actionBusy = false;
      });
  }

  private shareCurrentImage(): void {
    if (this.actionBusy) {
      return;
    }
    this.actionBusy = true;
    this.currentImageFile()
      .then((path: string) => {
        const context = getContext(this) as common.UIAbilityContext;
        return shareImage(context, path, '煎蛋无聊图');
      })
      .catch((e: Object) => toast('分享失败：' + errorMessage(e)))
      .finally(() => {
        this.actionBusy = false;
      });
  }

  @Builder
  actionMenu() {
    Menu() {
      MenuItem({ content: '保存图片' })
        .onClick(() => this.saveCurrentImage())
      MenuItem({ content: '分享图片' })
        .onClick(() => this.shareCurrentImage())
    }
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Swiper() {
        ForEach(this.urls, (url: string) => {
          CachedImage({
            url: url,
            full: true,
            onOpen: () => this.onClose()
          })
            .width('100%')
            .height('100%')
            .bindContextMenu(this.actionMenu, ResponseType.LongPress)
        }, (url: string) => url)
      }
      .index(this.index)
      .indicator(true)
      .loop(false)
      .onChange((value: number) => {
        this.currentIndex = value;
      })
      .width('100%')
      .height('100%')

      Row() {
        Text((this.currentIndex + 1) + ' / ' + this.urls.length)
          .fontSize(14)
          .fontColor('#FFFFFFFF')
          .backgroundColor('#80000000')
          .borderRadius(14)
          .padding({ left: 12, right: 12, top: 6, bottom: 6 })
        Blank()
        Text('关闭')
          .fontSize(15)
          .fontColor('#FFFFFFFF')
          .backgroundColor('#80000000')
          .borderRadius(14)
          .padding({ left: 14, right: 14, top: 6, bottom: 6 })
          .onClick(() => this.onClose())
      }
      .width('100%')
      .padding({ left: 16, right: 16, top: 20 })
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#FF000000')
  }
}
