import { common } from '@kit.AbilityKit';
import { fileIo } from '@kit.CoreFileKit';
import { photoAccessHelper } from '@kit.MediaLibraryKit';
import { AppColors, appColors, CARD_RADIUS } from '../common/Theme';
import { AnonymousStatus, CaptchaChallenge, emptyUserInfo, UserInfo } from '../common/Models';
import { CoreError, JandanApi } from '../common/Bridge';
import { errorMessage, toast } from '../common/Utils';

const MARKER_SIZE: number = 22;
const MAX_IMAGES: number = 9;
const MAX_FILE_BYTES: number = 10 * 1024 * 1024;
const MAX_CONTENT: number = 5000;

interface SubmitChannel {
  name: string;
  postId: string;
}

const SUBMIT_CHANNELS: SubmitChannel[] = [
  { name: '无聊图', postId: '26402' },
  { name: '女装', postId: '108629' },
  { name: '树洞', postId: '102312' }
];

/** Upload state of one picked gallery image. */
const ST_WAITING: number = 0;
const ST_UPLOADING: number = 1;
const ST_DONE: number = 2;
const ST_FAILED: number = 3;

@Observed
class PickedImage {
  localPath: string;
  fileName: string;
  status: number;
  error: string;

  constructor(localPath: string, fileName: string) {
    this.localPath = localPath;
    this.fileName = fileName;
    this.status = ST_WAITING;
    this.error = '';
  }
}

@Component
struct ImageTile {
  @ObjectLink img: PickedImage;
  onRemove: () => void = () => {};
  onRetry: () => void = () => {};
  @StorageLink('isDark') isDark: boolean = false;

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  build() {
    Stack() {
      Image(this.img.localPath)
        .width('100%')
        .height('100%')
        .objectFit(ImageFit.Cover)

      if (this.img.status === ST_UPLOADING) {
        Column() {
          LoadingProgress().width(24).height(24).color('#FFFFFFFF')
          Text('上传中…')
            .fontSize(11)
            .fontColor('#FFFFFFFF')
            .margin({ top: 4 })
        }
        .width('100%')
        .height('100%')
        .justifyContent(FlexAlign.Center)
        .backgroundColor('#66000000')
      } else if (this.img.status === ST_FAILED) {
        Column() {
          Text('!')
            .fontSize(18)
            .fontWeight(FontWeight.Bold)
            .fontColor('#FFFFFFFF')
          Text('点击重试')
            .fontSize(11)
            .fontColor('#FFFFFFFF')
            .margin({ top: 2 })
        }
        .width('100%')
        .height('100%')
        .justifyContent(FlexAlign.Center)
        .backgroundColor('#99D93025')
        .onClick(() => this.onRetry())
      } else if (this.img.status === ST_DONE) {
        Text('✓')
          .fontSize(16)
          .fontWeight(FontWeight.Bold)
          .fontColor('#FFFFFFFF')
          .textAlign(TextAlign.Center)
          .width(24)
          .height(24)
          .borderRadius(12)
          .backgroundColor('#CC1FA35C')
          .position({ x: 6, y: 6 })
      }

      Text('✕')
        .fontSize(13)
        .fontColor('#FFFFFFFF')
        .textAlign(TextAlign.Center)
        .width(22)
        .height(22)
        .borderRadius(11)
        .backgroundColor('#66000000')
        .position({ x: '100%', y: 0 })
        .translate({ x: '-100%' })
        .onClick(() => this.onRemove())
    }
    .width('32%')
    .aspectRatio(1)
    .borderRadius(8)
    .clip(true)
    .backgroundColor(this.colors().placeholder)
    .margin({ bottom: 6, right: '2%' })
  }
}

/**
 * 我要投稿 (mirrors https://jandan.net/ugc/create): pick channel, write text,
 * attach gallery images (each uploaded after guest shape-captcha verification
 * or with the logged-in session), then publish to /api/comment/create_new.
 */
@Component
export struct SubmitView {
  @Prop user: UserInfo = emptyUserInfo();
  initialPostId: string = '26402';
  @StorageLink('isDark') isDark: boolean = false;

  @State postId: string = '26402';
  @State nickname: string = '';
  @State email: string = '';
  @State anonNickname: string = '';
  @State anonEmail: string = '';
  @State anonymous: boolean = false;
  @State content: string = '';
  @State images: PickedImage[] = [];
  @State picking: boolean = false;
  @State publishing: boolean = false;
  @State guestVerified: boolean = false;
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

  private isLoggedIn(): boolean {
    return this.user.id > 0;
  }

  private extOf(uri: string): string {
    const name = uri.substring(uri.lastIndexOf('/') + 1);
    const dot = name.lastIndexOf('.');
    if (dot > 0) {
      return name.substring(dot).toLowerCase();
    }
    return '.jpg';
  }

  private mimeOf(ext: string): string {
    if (ext === '.png') {
      return 'image/png';
    }
    if (ext === '.gif') {
      return 'image/gif';
    }
    if (ext === '.webp') {
      return 'image/webp';
    }
    return 'image/jpeg';
  }

  private cacheCopy(uri: string, seq: number): string {
    const ctx = getContext(this) as common.UIAbilityContext;
    const ext = this.extOf(uri);
    const dest = ctx.cacheDir + '/ugc_' + Date.now().toString() + '_' + seq.toString() + ext;
    const src = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
    try {
      const dst = fileIo.openSync(dest, fileIo.OpenMode.READ_WRITE | fileIo.OpenMode.CREATE);
      fileIo.copyFileSync(src.fd, dst.fd);
      fileIo.closeSync(dst);
    } finally {
      fileIo.closeSync(src);
    }
    return dest;
  }

  private removeLocal(path: string): void {
    try {
      fileIo.unlinkSync(path);
    } catch (e) {
      // Best effort cleanup of the cache copy only.
    }
  }

  aboutToAppear(): void {
    let found = false;
    for (const ch of SUBMIT_CHANNELS) {
      if (ch.postId === this.initialPostId) {
        this.postId = ch.postId;
        found = true;
        break;
      }
    }
    if (!found) {
      this.postId = SUBMIT_CHANNELS[0].postId;
    }
    if (!this.isLoggedIn()) {
      JandanApi.ugcAnonymousStatus()
        .then((status: AnonymousStatus) => {
          this.guestVerified = status.valid;
        })
        .catch(() => {});
    }
  }

  // ----- image picking & upload --------------------------------------------

  private async pickImages(): Promise<void> {
    if (this.picking) {
      return;
    }
    if (this.images.length >= MAX_IMAGES) {
      toast('最多上传 ' + MAX_IMAGES.toString() + ' 张图片');
      return;
    }
    if (!this.isLoggedIn() && !this.guestVerified) {
      toast('请先完成安全验证');
      this.loadCaptcha();
      return;
    }
    this.picking = true;
    try {
      const options = new photoAccessHelper.PhotoSelectOptions();
      options.MIMEType = photoAccessHelper.PhotoViewMIMETypes.IMAGE_TYPE;
      options.maxSelectNumber = MAX_IMAGES - this.images.length;
      const picker = new photoAccessHelper.PhotoViewPicker();
      const result: photoAccessHelper.PhotoSelectResult = await picker.select(options);
      const uris = result.photoUris;
      for (let i = 0; i < uris.length; i++) {
        const uri = uris[i];
        const ext = this.extOf(uri);
        if (!this.mimeAllowed(ext)) {
          toast('不支持的图片格式：' + ext);
          continue;
        }
        let dest = '';
        try {
          dest = this.cacheCopy(uri, this.images.length + i);
        } catch (e) {
          toast('读取相册图片失败');
          continue;
        }
        let size = 0;
        try {
          size = fileIo.statSync(dest).size;
        } catch (e) {
          size = 0;
        }
        if (size > MAX_FILE_BYTES) {
          this.removeLocal(dest);
          toast('图片超过 10MB，无法上传');
          continue;
        }
        const fileName = dest.substring(dest.lastIndexOf('/') + 1);
        const picked = new PickedImage(dest, fileName);
        this.images.push(picked);
      }
    } catch (e) {
      // User cancelled the picker or the picker failed to open; nothing to do.
    } finally {
      this.picking = false;
    }
    await this.uploadPending();
  }

  private mimeAllowed(ext: string): boolean {
    return ext === '.jpg' || ext === '.jpeg' || ext === '.png' ||
      ext === '.gif' || ext === '.webp';
  }

  private async uploadPending(): Promise<void> {
    if (!this.isLoggedIn() && !this.guestVerified) {
      return;
    }
    for (const img of this.images) {
      if (img.status !== ST_WAITING) {
        continue;
      }
      await this.uploadOne(img);
    }
  }

  private async uploadOne(img: PickedImage): Promise<void> {
    img.status = ST_UPLOADING;
    img.error = '';
    try {
      const mime = this.mimeOf(this.extOf(img.localPath));
      const result = await JandanApi.ugcUpload(img.localPath, this.postId, img.fileName, mime);
      img.status = ST_DONE;
      const url = result.mw600.length > 0 ? result.mw600 : result.url;
      this.content = this.content.length > 0 && !this.content.endsWith('\n')
        ? this.content + '\n' + url
        : this.content + url;
    } catch (e) {
      img.status = ST_FAILED;
      img.error = errorMessage(e);
      toast(img.fileName + ' 上传失败：' + img.error);
    }
  }

  private removeImage(img: PickedImage): void {
    this.images = this.images.filter(
      (kept: PickedImage): boolean => kept.localPath !== img.localPath
    );
    this.removeLocal(img.localPath);
  }

  private retryImage(img: PickedImage): void {
    if (img.status !== ST_FAILED) {
      return;
    }
    img.status = ST_WAITING;
    this.uploadOne(img);
  }

  // ----- guest shape captcha (same challenge as the login flow) -------------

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
        toast('验证码加载失败：' + errorMessage(e));
      });
  }

  private closeCaptcha(): void {
    this.captchaVisible = false;
    this.captchaImage = '';
    this.captchaPrompt = '';
    this.markerX = -1;
    this.markerY = -1;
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
        this.closeCaptcha();
        JandanApi.ugcAnonymousVerify()
          .then(() => {
            this.guestVerified = true;
            toast('验证成功，可以上传图片了');
          })
          .catch((e: Object) => {
            toast('匿名上传验证失败：' + errorMessage(e));
          });
      })
      .catch((e: Object) => {
        this.captchaVerifying = false;
        toast(errorMessage(e));
        this.loadCaptcha();
      });
  }

  // ----- publish -------------------------------------------------------------

  private validate(): string {
    if (this.content.trim().length === 0) {
      return '内容不能为空';
    }
    const author = this.authorForPublish();
    if (author.length === 0) {
      return '昵称不可以为空';
    }
    const email = this.emailForPublish();
    if ((!this.isLoggedIn() || this.anonymous) && email.length === 0) {
      return '邮箱不可以为空';
    }
    for (const img of this.images) {
      if (img.status === ST_UPLOADING || img.status === ST_WAITING) {
        return '还有图片没有上传完成';
      }
    }
    return '';
  }

  private authorForPublish(): string {
    if (this.isLoggedIn() && !this.anonymous) {
      return this.user.nickname;
    }
    return this.isLoggedIn() ? this.anonNickname.trim() : this.nickname.trim();
  }

  private emailForPublish(): string {
    if (this.isLoggedIn() && !this.anonymous) {
      return '';
    }
    return this.isLoggedIn() ? this.anonEmail.trim() : this.email.trim();
  }

  private publish(): void {
    if (this.publishing) {
      return;
    }
    const problem = this.validate();
    if (problem.length > 0) {
      this.errorMsg = problem;
      return;
    }
    this.errorMsg = '';
    this.publishing = true;
    JandanApi.ugcPublish(
      this.authorForPublish(),
      this.emailForPublish(),
      this.postId,
      this.content.trim(),
      this.isLoggedIn() && this.anonymous
    )
      .then(() => {
        this.publishing = false;
        this.content = '';
        for (const img of this.images) {
          this.removeLocal(img.localPath);
        }
        this.images = [];
        toast('发布成功，请等待管理员审核！');
      })
      .catch((e: Object) => {
        this.publishing = false;
        if (e instanceof CoreError && e.kind === 'auth') {
          this.errorMsg = '投稿前请先完成安全验证';
          this.loadCaptcha();
          return;
        }
        this.errorMsg = errorMessage(e);
      });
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
  channelPicker() {
    Column() {
      Text('投稿到')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ bottom: 8 })
      Row() {
        ForEach(SUBMIT_CHANNELS, (ch: SubmitChannel) => {
          Text(ch.name)
            .fontSize(13)
            .fontWeight(this.postId === ch.postId ? FontWeight.Medium : FontWeight.Normal)
            .fontColor(this.postId === ch.postId
              ? this.colors().onAccent : this.colors().subText)
            .backgroundColor(this.postId === ch.postId
              ? this.colors().accent : this.colors().chip)
            .borderRadius(14)
            .padding({ left: 14, right: 14, top: 7, bottom: 7 })
            .margin({ right: 8 })
            .onClick(() => {
              if (this.postId !== ch.postId) {
                this.postId = ch.postId;
                for (const img of this.images) {
                  if (img.status === ST_DONE) {
                    img.status = ST_WAITING;
                  }
                }
                this.uploadPending();
              }
            })
        }, (ch: SubmitChannel) => ch.postId)
      }
      .width('100%')
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 14, bottom: 14 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  @Builder
  guestIdentity() {
    Column() {
      Text('昵称')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ bottom: 8 })
      TextInput({ placeholder: '请输入昵称', text: this.nickname })
        .height(42)
        .fontSize(15)
        .fontColor(this.colors().text)
        .placeholderColor(this.colors().subText)
        .placeholderFont({ size: 15 })
        .backgroundColor(this.colors().placeholder)
        .borderRadius(8)
        .padding({ left: 12, right: 12 })
        .onChange((value: string) => {
          this.nickname = value;
          this.errorMsg = '';
        })

      Text('邮箱')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ top: 14, bottom: 8 })
      TextInput({ placeholder: '请输入邮箱（不公开）', text: this.email })
        .height(42)
        .fontSize(15)
        .fontColor(this.colors().text)
        .placeholderColor(this.colors().subText)
        .placeholderFont({ size: 15 })
        .backgroundColor(this.colors().placeholder)
        .borderRadius(8)
        .padding({ left: 12, right: 12 })
        .onChange((value: string) => {
          this.email = value;
          this.errorMsg = '';
        })

      Row() {
        Text('图片上传验证')
          .fontSize(13)
          .fontColor(this.colors().subText)
          .layoutWeight(1)
        if (this.guestVerified) {
          Text('已验证 ✓')
            .fontSize(13)
            .fontColor(this.colors().accent)
        } else {
          Text('去验证')
            .fontSize(13)
            .fontColor(this.colors().accent)
            .padding({ left: 10, right: 10, top: 5, bottom: 5 })
            .backgroundColor(this.colors().chip)
            .borderRadius(12)
            .onClick(() => this.loadCaptcha())
        }
      }
      .width('100%')
      .margin({ top: 14 })

      Text('游客投稿图片前需要完成安全验证，文字投稿可直接发布。')
        .fontSize(12)
        .fontColor(this.colors().subText)
        .width('100%')
        .margin({ top: 6 })
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 14, bottom: 14 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  @Builder
  memberIdentity() {
    Column() {
      Row() {
        Text(this.user.nickname.length > 0 ? this.user.nickname.substring(0, 1) : '蛋')
          .fontSize(18)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().onAccent)
          .textAlign(TextAlign.Center)
          .width(44)
          .height(44)
          .borderRadius(22)
          .backgroundColor(this.colors().accent)
        Column() {
          Text(this.user.nickname)
            .fontSize(15)
            .fontWeight(FontWeight.Medium)
            .fontColor(this.colors().text)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
          Text('登录用户，投稿会显示你的昵称')
            .fontSize(12)
            .fontColor(this.colors().subText)
            .margin({ top: 2 })
        }
        .alignItems(HorizontalAlign.Start)
        .layoutWeight(1)
        .margin({ left: 10 })
        Toggle({ type: ToggleType.Switch, isOn: this.anonymous })
          .onChange((isOn: boolean) => {
            this.anonymous = isOn;
            this.errorMsg = '';
          })
      }
      .width('100%')

      if (this.anonymous) {
        Text('匿名昵称')
          .fontSize(14)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .width('100%')
          .margin({ top: 14, bottom: 8 })
        TextInput({ placeholder: '请输入匿名昵称', text: this.anonNickname })
          .height(42)
          .fontSize(15)
          .fontColor(this.colors().text)
          .placeholderColor(this.colors().subText)
          .placeholderFont({ size: 15 })
          .backgroundColor(this.colors().placeholder)
          .borderRadius(8)
          .padding({ left: 12, right: 12 })
          .onChange((value: string) => {
            this.anonNickname = value;
            this.errorMsg = '';
          })

        Text('匿名邮箱')
          .fontSize(14)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .width('100%')
          .margin({ top: 14, bottom: 8 })
        TextInput({ placeholder: '请输入邮箱（不公开）', text: this.anonEmail })
          .height(42)
          .fontSize(15)
          .fontColor(this.colors().text)
          .placeholderColor(this.colors().subText)
          .placeholderFont({ size: 15 })
          .backgroundColor(this.colors().placeholder)
          .borderRadius(8)
          .padding({ left: 12, right: 12 })
          .onChange((value: string) => {
            this.anonEmail = value;
            this.errorMsg = '';
          })

        Text('匿名投稿不会关联你的账号，但仍需填写昵称和邮箱。')
          .fontSize(12)
          .fontColor(this.colors().subText)
          .width('100%')
          .margin({ top: 8 })
      }
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 14, bottom: 14 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  @Builder
  contentEditor() {
    Column() {
      Row() {
        Text('内容')
          .fontSize(14)
          .fontWeight(FontWeight.Medium)
          .fontColor(this.colors().text)
          .layoutWeight(1)
        Text(this.content.length.toString() + '/' + MAX_CONTENT.toString())
          .fontSize(12)
          .fontColor(this.colors().subText)
      }
      .width('100%')
      .margin({ bottom: 8 })

      TextArea({ placeholder: '分享你的见闻…', text: this.content })
        .height(140)
        .fontSize(15)
        .maxLength(MAX_CONTENT)
        .fontColor(this.colors().text)
        .placeholderColor(this.colors().subText)
        .placeholderFont({ size: 15 })
        .backgroundColor(this.colors().placeholder)
        .borderRadius(8)
        .padding(12)
        .onChange((value: string) => {
          this.content = value;
          this.errorMsg = '';
        })
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 14, bottom: 14 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  @Builder
  imageSection() {
    Column() {
      Text('图片（最多 ' + MAX_IMAGES.toString() + ' 张，单张不超过 10MB）')
        .fontSize(14)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.colors().text)
        .width('100%')
        .margin({ bottom: 10 })

      Flex({ wrap: FlexWrap.Wrap }) {
        ForEach(this.images, (img: PickedImage) => {
          ImageTile({
            img: img,
            onRemove: () => this.removeImage(img),
            onRetry: () => this.retryImage(img)
          })
        }, (img: PickedImage) => img.localPath)

        if (this.images.length < MAX_IMAGES) {
          Column() {
            if (this.picking) {
              LoadingProgress().width(22).height(22).color(this.colors().subText)
            } else {
              Text('+')
                .fontSize(26)
                .fontWeight(FontWeight.Medium)
                .fontColor(this.colors().subText)
            }
            Text('添加图片')
              .fontSize(11)
              .fontColor(this.colors().subText)
              .margin({ top: 4 })
          }
          .width('32%')
          .aspectRatio(1)
          .borderRadius(8)
          .backgroundColor(this.colors().placeholder)
          .border({
            width: 1,
            color: this.colors().divider,
            style: BorderStyle.Dashed
          })
          .justifyContent(FlexAlign.Center)
          .margin({ bottom: 6 })
          .onClick(() => {
            this.pickImages();
          })
        }
      }
      .width('100%')

      if (!this.isLoggedIn() && !this.guestVerified) {
        Text('完成安全验证后才能上传图片')
          .fontSize(12)
          .fontColor(this.colors().subText)
          .width('100%')
          .margin({ top: 4 })
      }
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 14, bottom: 14 })
    .backgroundColor(this.colors().card)
    .borderRadius(CARD_RADIUS)
  }

  build() {
    Stack() {
      Scroll() {
        Column() {
          this.channelPicker()

          if (this.isLoggedIn()) {
            this.memberIdentity()
          } else {
            this.guestIdentity()
          }

          this.contentEditor()
          this.imageSection()

          if (this.errorMsg.length > 0) {
            Text(this.errorMsg)
              .fontSize(12)
              .fontColor(this.colors().danger)
              .width('100%')
              .margin({ top: 10 })
          }

          Button(this.publishing ? '发布中…' : '投稿', { type: ButtonType.Capsule })
            .width('100%')
            .height(46)
            .fontSize(16)
            .fontWeight(FontWeight.Medium)
            .fontColor(this.colors().onAccent)
            .backgroundColor(this.colors().accent)
            .margin({ top: 14, bottom: 30 })
            .enabled(!this.publishing)
            .onClick(() => this.publish())
        }
        .width('100%')
        .constraintSize({ maxWidth: 480 })
        .padding({ left: 12, right: 12, top: 12 })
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
