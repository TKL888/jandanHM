import { fileUri } from '@kit.CoreFileKit';
import { JandanApi } from '../common/Bridge';
import { ImageResult } from '../common/Models';
import { AppColors, appColors } from '../common/Theme';

/**
 * Every pixel is downloaded and cached by the Rust core. The component only
 * renders the sandbox file returned by `JandanApi.image`.
 */
@Component
export struct CachedImage {
  @Prop url: string = '';
  @Prop full: boolean = false;
  @State localPath: string = '';
  @State failed: boolean = false;
  @State loading: boolean = true;
  @StorageLink('isDark') isDark: boolean = false;
  onOpen: () => void = () => {};

  private async load(): Promise<void> {
    if (this.url.length === 0) {
      this.loading = false;
      this.failed = true;
      return;
    }
    this.failed = false;
    this.loading = true;
    try {
      const result: ImageResult = await JandanApi.image(this.url, this.full);
      this.localPath = result.path;
    } catch (e) {
      this.failed = true;
    }
    this.loading = false;
  }

  private imageUri(): string {
    try {
      return fileUri.getUriFromPath(this.localPath);
    } catch (e) {
      return 'file://' + this.localPath;
    }
  }

  aboutToAppear(): void {
    this.load().catch(() => {});
  }

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  build() {
    Stack({ alignContent: Alignment.Center }) {
      if (this.localPath.length > 0) {
        Image(this.imageUri())
          .width('100%')
          .height('100%')
          .objectFit(this.full ? ImageFit.Contain : ImageFit.Cover)
          .backgroundColor(this.full ? this.colors().bg : this.colors().placeholder)
          .interpolation(ImageInterpolation.Medium)
          .draggable(false)
      } else if (this.failed) {
        Column() {
          Text('图片加载失败')
            .fontSize(12)
            .fontColor(this.colors().subText)
          Text('点击重试')
            .fontSize(12)
            .fontColor(this.colors().accent)
            .margin({ top: 6 })
        }
        .justifyContent(FlexAlign.Center)
        .width('100%')
        .height('100%')
      } else {
        LoadingProgress()
          .width(26)
          .height(26)
          .color(this.colors().accent)
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.full ? this.colors().bg : this.colors().placeholder)
    .borderRadius(8)
    .clip(true)
    .onClick(() => {
      if (this.failed) {
        this.load().catch(() => {});
      } else if (this.localPath.length > 0) {
        this.onOpen();
      }
    })
  }
}
