import { AppColors, appColors } from '../common/Theme';
import { LOAD_EMPTY, LOAD_ERROR, LOAD_LOADING } from '../common/Utils';

/** Unified loading / network-error / empty-data state with a retry action. */
@Component
export struct StateView {
  @Prop state: number = 0;
  @Prop message: string = '';
  @StorageLink('isDark') isDark: boolean = false;
  onRetry: () => void = () => {};
  /** Non-empty enables the "open original page in ArkWeb" fallback action. */
  webHint: string = '';
  onOpenWeb: () => void = () => {};

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  build() {
    Column() {
      if (this.state === LOAD_LOADING) {
        LoadingProgress().width(40).height(40).color(this.colors().accent)
        Text('正在加载…')
          .fontSize(14)
          .fontColor(this.colors().subText)
          .margin({ top: 12 })
      } else {
        Text(this.state === LOAD_ERROR ? '加载失败' : '暂无内容')
          .fontSize(17)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
        Text(this.message.length > 0
          ? this.message
          : (this.state === LOAD_ERROR ? '请检查网络后重试' : '换个频道看看吧'))
          .fontSize(13)
          .fontColor(this.colors().subText)
          .textAlign(TextAlign.Center)
          .margin({ top: 8, left: 24, right: 24 })
        if (this.state === LOAD_ERROR) {
          Row() {
            Text('重试')
              .fontSize(14)
              .fontColor(this.colors().onAccent)
              .backgroundColor(this.colors().accent)
              .borderRadius(18)
              .padding({ left: 22, right: 22, top: 8, bottom: 8 })
              .onClick(() => this.onRetry())
            if (this.webHint.length > 0) {
              Text(this.webHint)
                .fontSize(14)
                .fontColor(this.colors().accent)
                .backgroundColor(this.colors().chip)
                .borderRadius(18)
                .padding({ left: 18, right: 18, top: 8, bottom: 8 })
                .margin({ left: 10 })
                .onClick(() => this.onOpenWeb())
            }
          }
          .margin({ top: 18 })
        }
      }
    }
    .width('100%')
    .layoutWeight(1)
    .justifyContent(FlexAlign.Center)
    .alignItems(HorizontalAlign.Center)
  }
}
