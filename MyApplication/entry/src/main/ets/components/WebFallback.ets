import { webview } from '@kit.ArkWeb';
import { JandanApi } from '../common/Bridge';
import { AppColors, appColors, TOOLBAR_HEIGHT } from '../common/Theme';

/**
 * Fallback viewer for plan B: when the Rust parser cannot produce content
 * (site changed, login required, transient failure), show the original page
 * with ArkWeb. It does not inject scripts or restyle the third-party page.
 */
@Component
export struct WebFallback {
  @Prop url: string = '';
  @Prop title: string = '原网页';
  @State loading: boolean = true;
  @State progress: number = 0;
  @State errorMsg: string = '';
  @StorageLink('isDark') isDark: boolean = false;
  private controller: webview.WebviewController = new webview.WebviewController();

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private reload(): void {
    this.errorMsg = '';
    this.loading = true;
    this.progress = 0;
    try {
      this.controller.refresh();
    } catch (e) {
      this.loading = false;
      this.errorMsg = '刷新失败，请稍后重试';
    }
  }

  private goBack(): void {
    try {
      if (this.controller.accessBackward()) {
        this.controller.backward();
      } else {
        this.controller.loadUrl(this.url);
      }
    } catch (e) {
      // No browsing history, keep the current page.
    }
  }

  build() {
    Column() {
      Row() {
        Text('返回')
          .fontSize(14)
          .fontColor(this.colors().text)
          .padding({ left: 12, right: 14, top: 8, bottom: 8 })
          .onClick(() => this.goBack())
        Text(this.title)
          .fontSize(15)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .layoutWeight(1)
        Text('刷新')
          .fontSize(13)
          .fontColor(this.colors().accent)
          .padding({ left: 10, right: 12, top: 8, bottom: 8 })
          .onClick(() => this.reload())
      }
      .width('100%')
      .height(TOOLBAR_HEIGHT)
      .backgroundColor(this.colors().surface)

      if (this.url.length === 0) {
        Column() {
          Text('没有可用的网页地址')
            .fontSize(14)
            .fontColor(this.colors().subText)
        }
        .width('100%')
        .layoutWeight(1)
        .justifyContent(FlexAlign.Center)
      } else if (JandanApi.isPreviewMode()) {
        // Previewer has no Web engine; show an explicit hint instead of a blank area.
        Column() {
          Text('预览器不支持 Web 组件')
            .fontSize(16)
            .fontWeight(FontWeight.Medium)
            .fontColor(this.colors().text)
          Text('请在真机或模拟器上查看原网页')
            .fontSize(13)
            .fontColor(this.colors().subText)
            .margin({ top: 10 })
          Text(this.url)
            .fontSize(12)
            .fontColor(this.colors().accent)
            .textAlign(TextAlign.Center)
            .margin({ top: 16, left: 24, right: 24 })
        }
        .width('100%')
        .layoutWeight(1)
        .justifyContent(FlexAlign.Center)
        .alignItems(HorizontalAlign.Center)
      } else {
        Stack({ alignContent: Alignment.TopStart }) {
          Web({ src: this.url, controller: this.controller })
            .width('100%')
            .height('100%')
            .javaScriptAccess(true)
            .domStorageAccess(true)
            .mixedMode(MixedMode.None)
            .onPageBegin(() => {
              this.errorMsg = '';
              this.loading = true;
            })
            .onPageEnd(() => {
              this.loading = false;
            })
            .onProgressChange((event: OnProgressChangeEvent) => {
              this.progress = event.newProgress;
            })
            .onErrorReceive((event: OnErrorReceiveEvent) => {
              this.loading = false;
              this.errorMsg = event.error.getErrorInfo();
            })
            .onHttpErrorReceive((event: OnHttpErrorReceiveEvent) => {
              if (event.request.isMainFrame()) {
                this.loading = false;
                this.errorMsg = '网页返回 HTTP 错误';
              }
            })

          if (this.loading && this.progress < 100) {
            Progress({ value: this.progress, total: 100, type: ProgressType.Linear })
              .width('100%')
              .height(3)
              .color(this.colors().accent)
          }

          if (this.errorMsg.length > 0) {
            Column() {
              Text('网页加载失败')
                .fontSize(16)
                .fontWeight(FontWeight.Medium)
                .fontColor(this.colors().text)
              Text(this.errorMsg)
                .fontSize(12)
                .fontColor(this.colors().subText)
                .textAlign(TextAlign.Center)
                .margin({ top: 8, left: 24, right: 24 })
              Text('重新加载')
                .fontSize(14)
                .fontColor(this.colors().onAccent)
                .backgroundColor(this.colors().accent)
                .borderRadius(18)
                .padding({ left: 22, right: 22, top: 8, bottom: 8 })
                .margin({ top: 18 })
                .onClick(() => this.reload())
            }
            .width('100%')
            .height('100%')
            .justifyContent(FlexAlign.Center)
            .alignItems(HorizontalAlign.Center)
            .backgroundColor(this.colors().bg)
          }
        }
        .width('100%')
        .layoutWeight(1)
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.colors().bg)
  }
}
