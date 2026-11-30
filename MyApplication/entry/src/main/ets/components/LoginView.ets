import { AppColors, appColors, CARD_RADIUS } from '../common/Theme';
import { CaptchaChallenge, emptyUserInfo, UserInfo } from '../common/Models';
import { JandanApi } from '../common/Bridge';
import { errorMessage, toast } from '../common/Utils';

const REGISTER_URL: string = 'https://jandan.net/member/reg';
const FORGOT_URL: string = 'https://jandan.net/member/forgot';
const MARKER_SIZE: number = 22;

/**
 * Member login (mirrors https://jandan.net/member/login): nickname + password
 * form protected by a shape captcha. The captcha click position is normalized
 * to 0..1 and verified by the Rust core together with the challenge cookie.
 */
@Component
export struct LoginView {
  @Prop user: UserInfo = emptyUserInfo();
  onUserChange: (user: UserInfo) => void = (_user: UserInfo) => {};
  onOpenWeb: (url: string) => void = () => {};
  @StorageLink('isDark') isDark: boolean = false;

  @State username: string = '';
  @State password: string = '';
  @State submitting: boolean = false;
  @State errorMsg: string = '';
  @State captchaVisible: boolean = false;
  @State captchaImage: string = '';
  @State captchaPrompt: string = '';
  @State captchaLoading: boolean = false;
  @State captchaVerifying: boolean = false;
  @State markerX: number = -1;
  @State markerY: number = -1;

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private isloggedIn(): boolean {
    return this.user.id > 0;
  }

  private submit(): void {
    if (this.submitting) {
      return;
    }
    const name = this.username.trim();
    if (name.length === 0) {
      this.errorMsg = '用户名不可以为空';
      return;
    }
    if (this.password.length === 0) {
      this.errorMsg = '密码不可以为空';
      return;
    }
    if (this.password.length < 6) {
      this.errorMsg = '密码至少为6个字符';
      return;
    }
    this.errorMsg = '';
    this.submitting = true;
    this.loadCaptcha();
  }

  private loadCaptcha(): void {
    this.captchaLoading = true;
    this.markerX = -1;
    this.markerY = -1;
    this.captchaImage = '';
    this.captchaPrompt = '';
    JandanApi.authCaptcha()
      .then((challenge: CaptchaChallenge) => {
        this.captchaImage = challenge.image;
        this.captchaPrompt = challenge.prompt;
        this.captchaLoading = false;
        this.captchaVisible = true;
      })
      .catch((e: Object) => {
        this.captchaLoading = false;
        this.submitting = false;
        this.errorMsg = errorMessage(e);
      });
  }

  private closeCaptcha(): void {
    this.captchaVisible = false;
    this.captchaImage = '';
    this.captchaPrompt = '';
    this.markerX = -1;
    this.markerY = -1;
    this.submitting = false;
  }

  private onCaptchaClick(event: ClickEvent): void {
    if (this.captchaLoading || this.captchaVerifying || this.captchaImage.length === 0) {
      return;
    }
    const width = Number(event.target.area.width);
    const height = Number(event.target.area.height);
    if (!(width > 0) || !(height > 0)) {
      return;
    }
    const x = event.x / width;
    const y = event.y / height;
    this.markerX = event.x - MARKER_SIZE / 2;
    this.markerY = event.y - MARKER_SIZE / 2;
    this.captchaVerifying = true;
    JandanApi.authCaptchaVerify(x, y)
      .then(() => {
        this.captchaVerifying = false;
        this.captchaVisible = false;
        this.captchaImage = '';
        this.markerX = -1;
        this.markerY = -1;
        this.doLogin();
      })
      .catch((e: Object) => {
        this.captchaVerifying = false;
        toast(errorMessage(e));
        this.loadCaptcha();
      });
  }

  private doLogin(): void {
    JandanApi.authLogin(this.username.trim(), this.password)
      .then((user: UserInfo) => {
        this.submitting = false;
        this.password = '';
        this.onUserChange(user);
        toast('登录成功！欢迎回来！');
      })
      .catch((e: Object) => {
        this.submitting = false;
        this.errorMsg = errorMessage(e);
      });
  }

  private logout(): void {
    JandanApi.authLogout()
      .then(() => {
        this.onUserChange(emptyUserInfo());
        toast('已退出登录');
      })
      .catch((e: Object) => toast(errorMessage(e)));
  }

  @Builder
  captchaDialog() {
    Column() {
      Row() {
        Text('安全验证')
          .fontSize(15)
          .fontWeight(FontWeight.Medium)
          .fontColor('#FFF0F0F0')
          .layoutWeight(1)
        Text('↻')
          .fontSize(18)
          .fontColor('#FFFFFFFF')
          .textAlign(TextAlign.Center)
          .width(32)
          .height(32)
          .borderRadius(6)
          .backgroundColor('#59000000')
          .onClick(() => this.loadCaptcha())
        Text('✕')
          .fontSize(16)
          .fontColor('#FFFFFFFF')
          .textAlign(TextAlign.Center)
          .width(32)
          .height(32)
          .borderRadius(6)
          .backgroundColor('#59000000')
          .margin({ left: 6 })
          .onClick(() => this.closeCaptcha())
      }
      .width('100%')

      Stack({ alignContent: Alignment.TopStart }) {
        if (this.captchaImage.length > 0) {
          Image(this.captchaImage)
            .width('100%')
            .objectFit(ImageFit.Contain)
            .borderRadius(6)
            .onClick((event: ClickEvent) => this.onCaptchaClick(event))
        } else {
          Column() {
            if (this.captchaLoading) {
              LoadingProgress().width(26).height(26).color('#FF9AA4B0')
            }
            Text(this.captchaLoading ? '正在加载验证码…' : '验证码加载失败')
              .fontSize(14)
              .fontColor('#FF666666')
              .margin({ top: 8 })
            Text('点击重新加载')
              .fontSize(13)
              .fontColor('#FF2F6BED')
              .padding({ top: 6, bottom: 6, left: 10, right: 10 })
              .onClick(() => this.loadCaptcha())
          }
          .width('100%')
          .height(180)
          .justifyContent(FlexAlign.Center)
          .alignItems(HorizontalAlign.Center)
          .borderRadius(6)
          .backgroundColor('#FFE8E8E4')
        }

        if (this.markerX >= 0) {
          Stack()
            .width(MARKER_SIZE)
            .height(MARKER_SIZE)
            .borderRadius(MARKER_SIZE / 2)
            .backgroundColor('#40FF4D4F')
            .border({ width: 2, color: '#FFFF4D4F' })
            .position({ x: this.markerX, y: this.markerY })
        }

        if (this.captchaVerifying) {
          Text('验证中…')
            .fontSize(13)
            .fontColor('#FFFFFFFF')
            .backgroundColor('#8C000000')
            .borderRadius(14)
            .padding({ left: 12, right: 12, top: 6, bottom: 6 })
            .position({ x: '50%', y: '50%' })
            .translate({ x: '-50%', y: '-50%' })
        }
      }
      .width('100%')
      .clip(true)
      .borderRadius(6)
      .margin({ top: 10 })

      Text(this.captchaPrompt.length > 0 ? this.captchaPrompt : '请点击图中对应的图案')
        .fontSize(17)
        .fontWeight(FontWeight.Medium)
        .fontColor('#FFC8C8C8')
        .letterSpacing(0.3)
        .textAlign(TextAlign.Center)
        .width('100%')
        .padding({ top: 12, bottom: 14, left: 14, right: 14 })
        .backgroundColor('#FF454545')
        .border({ width: { top: 1 }, color: '#FF2F6F6F' })
        .borderRadius({ topLeft: 0, topRight: 0, bottomLeft: 10, bottomRight: 10 })
        .margin({ top: 10 })
    }
    .width('92%')
    .constraintSize({ maxWidth: 420 })
    .padding({ left: 12, right: 12, top: 12 })
    .backgroundColor('#FF3A3A3A')
    .borderRadius(10)
  }

  @Builder
  loginForm() {
    Column() {
      Text('煎蛋')
        .fontSize(34)
        .fontWeight(FontWeight.Bold)
        .fontColor(this.colors().accent)
        .margin({ top: 8, bottom: 28 })

      Text('昵称')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ bottom: 8 })
      TextInput({ placeholder: '请输入昵称', text: this.username })
        .height(44)
        .fontSize(15)
        .fontColor(this.colors().text)
        .placeholderColor(this.colors().subText)
        .placeholderFont({ size: 15 })
        .backgroundColor(this.colors().placeholder)
        .borderRadius(8)
        .padding({ left: 12, right: 12 })
        .onChange((value: string) => {
          this.username = value;
          this.errorMsg = '';
        })
        .onSubmit(() => this.submit())

      Text('密码')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ top: 18, bottom: 8 })
      TextInput({ placeholder: '请输入密码', text: this.password })
        .type(InputType.Password)
        .showPasswordIcon(true)
        .height(44)
        .fontSize(15)
        .fontColor(this.colors().text)
        .placeholderColor(this.colors().subText)
        .placeholderFont({ size: 15 })
        .backgroundColor(this.colors().placeholder)
        .borderRadius(8)
        .padding({ left: 12, right: 12 })
        .onChange((value: string) => {
          this.password = value;
          this.errorMsg = '';
        })
        .onSubmit(() => this.submit())

      if (this.errorMsg.length > 0) {
        Text(this.errorMsg)
          .fontSize(12)
          .fontColor(this.colors().danger)
          .width('100%')
          .margin({ top: 10 })
      }

      Button(this.submitting ? '登录中…' : '登录煎蛋', { type: ButtonType.Capsule })
        .width('100%')
        .height(46)
        .fontSize(16)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().onAccent)
        .backgroundColor(this.colors().accent)
        .margin({ top: 22 })
        .enabled(!this.submitting)
        .onClick(() => this.submit())

      Row() {
        Text('没有账号？点这里注册')
          .fontSize(13)
          .fontColor(this.colors().accent)
          .onClick(() => this.onOpenWeb(REGISTER_URL))
        Blank()
        Text('忘记密码')
          .fontSize(13)
          .fontColor(this.colors().accent)
          .onClick(() => this.onOpenWeb(FORGOT_URL))
      }
      .width('100%')
      .margin({ top: 16, bottom: 8 })
    }
    .width('100%')
    .padding({ left: 24, right: 24, top: 12, bottom: 24 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  @Builder
  profilePanel() {
    Column() {
      Text(this.user.nickname.length > 0 ? this.user.nickname.substring(0, 1) : '蛋')
        .fontSize(26)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().onAccent)
        .textAlign(TextAlign.Center)
        .width(64)
        .height(64)
        .borderRadius(32)
        .backgroundColor(this.colors().accent)

      Text(this.user.nickname)
        .fontSize(18)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .margin({ top: 14 })

      Text(this.user.membership > 0 ? '煎蛋会员' : '普通用户')
        .fontSize(12)
        .fontColor(this.colors().subText)
        .margin({ top: 6 })

      Text('欢迎回来！登录后可以发布主题、参与 OO/XX 投票、收藏内容。')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .textAlign(TextAlign.Center)
        .lineHeight(20)
        .margin({ top: 14, left: 8, right: 8 })

      Button('退出登录', { type: ButtonType.Capsule })
        .width('100%')
        .height(42)
        .fontSize(15)
        .fontColor(this.colors().danger)
        .backgroundColor(Color.Transparent)
        .border({ width: 1, color: this.colors().danger })
        .margin({ top: 22 })
        .onClick(() => this.logout())
    }
    .width('100%')
    .padding({ left: 24, right: 24, top: 28, bottom: 24 })
    .alignItems(HorizontalAlign.Center)
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  build() {
    Stack() {
      Scroll() {
        Column() {
          if (this.isloggedIn()) {
            this.profilePanel()
          } else {
            this.loginForm()
          }
        }
        .width('100%')
        .constraintSize({ maxWidth: 480 })
        .padding({ left: 16, right: 16, top: 16, bottom: 32 })
        .alignItems(HorizontalAlign.Center)
      }
      .scrollBar(BarState.Off)
      .width('100%')
      .height('100%')
      .align(Alignment.Center)

      if (this.captchaVisible) {
        Column() {
          this.captchaDialog()
        }
        .width('100%')
        .height('100%')
        .justifyContent(FlexAlign.Center)
        .alignItems(HorizontalAlign.Center)
        .backgroundColor('#B8000000')
        .onClick(() => this.closeCaptcha())
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.colors().bg)
  }
}
