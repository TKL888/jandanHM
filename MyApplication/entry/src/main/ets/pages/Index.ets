import { common, ConfigurationConstant } from '@kit.AbilityKit';
import { mediaquery } from '@kit.ArkUI';
import { JandanApi } from '../common/Bridge';
import {
  AppSettings, CacheInfo, Channel, emptyFeedItem, emptyUserInfo, fallbackChannels,
  FeedItem, FeedPage, ToggleResult, UserInfo
} from '../common/Models';
import { AppColors, appColors, TOOLBAR_HEIGHT } from '../common/Theme';
import {
  bytesText, errorMessage, hasNetwork, LOAD_EMPTY, LOAD_ERROR, LOAD_IDLE,
  LOAD_LOADING, toast
} from '../common/Utils';
import { DetailView } from '../components/DetailView';
import { FeedCard } from '../components/FeedCard';
import { ImageViewer } from '../components/ImageViewer';
import { LoginView } from '../components/LoginView';
import { StateView } from '../components/StateView';
import { SubmitView } from '../components/SubmitView';
import { WebFallback } from '../components/WebFallback';

@Entry
@Component
struct Index {
  private navStack: NavPathStack = new NavPathStack();
  private wideListener: mediaquery.MediaQueryListener =
    mediaquery.matchMediaSync('(600vp <= width)');
  @StorageLink('isDark') isDark: boolean = false;

  @State channels: Channel[] = fallbackChannels();
  @State activeChannel: string = 'news';
  @State items: FeedItem[] = [];
  @State favoriteIds: string[] = [];
  @State nextPage: number = -1;
  @State loadState: number = LOAD_LOADING;
  @State errorMsg: string = '';
  @State note: string = '';
  @State offlineHint: string = '';
  @State isRefreshing: boolean = false;
  @State isLoadingMore: boolean = false;
  @State showFavorites: boolean = false;
  @State isWide: boolean = false;
  @State viewerUrls: string[] = [];
  @State viewerIndex: number = 0;
  @State detailItem: FeedItem = emptyFeedItem();
  @State webUrl: string = '';
  @State currentUser: UserInfo = emptyUserInfo();

  private onWidthChange: (result: mediaquery.MediaQueryResult) => void =
    (result: mediaquery.MediaQueryResult): void => {
      this.isWide = result.matches;
    };

  private colors(): AppColors {
    return appColors(this.isDark);
  }

  private defaultPage(): number {
    for (const ch of this.channels) {
      if (ch.id === this.activeChannel) {
        return ch.kind === 'api' ? 0 : 1;
      }
    }
    return this.activeChannel === 'news' ? 1 : 0;
  }

  private applyDarkMode(dark: boolean): void {
    try {
      const ctx = getContext(this) as common.UIAbilityContext;
      ctx.getApplicationContext().setColorMode(
        dark
          ? ConfigurationConstant.ColorMode.COLOR_MODE_DARK
          : ConfigurationConstant.ColorMode.COLOR_MODE_LIGHT
      );
    } catch (e) {
      // Color mode fallback: in-app palette still switches via AppStorage.
    }
    JandanApi.settingsSet({ darkMode: dark }).catch(() => {});
  }

  private loadChannels(): void {
    JandanApi.channels()
      .then((list: Channel[]) => {
        if (list.length > 0) {
          this.channels = list;
        }
      })
      .catch(() => { this.channels = fallbackChannels(); });
  }

  private refreshFavoriteIds(): void {
    JandanApi.favoritesList()
      .then((list: FeedItem[]) => {
        this.favoriteIds = list.map((item: FeedItem): string => item.id);
      })
      .catch(() => {});
  }

  private loadFavorites(): void {
    JandanApi.favoritesList()
      .then((list: FeedItem[]) => {
        this.items = list;
        this.favoriteIds = list.map((item: FeedItem): string => item.id);
        this.nextPage = -1;
        this.note = '';
        this.offlineHint = '';
        this.loadState = list.length === 0 ? LOAD_EMPTY : LOAD_IDLE;
        this.isRefreshing = false;
        this.isLoadingMore = false;
      })
      .catch((e: Object) => {
        this.errorMsg = errorMessage(e);
        this.loadState = this.items.length === 0 ? LOAD_ERROR : LOAD_IDLE;
        this.isRefreshing = false;
      });
  }

  private loadFeed(refresh: boolean): void {
    if (this.showFavorites) {
      this.loadFavorites();
      return;
    }
    const page = refresh ? this.defaultPage() : this.nextPage;
    if (!refresh && page < 0) {
      return;
    }
    if (!refresh) {
      this.isLoadingMore = true;
    } else if (this.items.length === 0) {
      this.loadState = LOAD_LOADING;
    }

    JandanApi.feed(this.activeChannel, page, refresh)
      .then((result: FeedPage) => {
        this.items = refresh ? result.items : this.items.concat(result.items);
        this.nextPage = result.nextPage;
        this.note = result.note;
        this.offlineHint = result.stale
          ? '当前为离线缓存内容'
          : (result.fromCache ? '已缓存' : '');
        this.loadState = this.items.length === 0 ? LOAD_EMPTY : LOAD_IDLE;
        this.isRefreshing = false;
        this.isLoadingMore = false;
      })
      .catch((e: Object) => {
        this.errorMsg = errorMessage(e);
        if (this.items.length === 0) {
          this.loadState = LOAD_ERROR;
        } else {
          toast(this.errorMsg);
        }
        this.isRefreshing = false;
        this.isLoadingMore = false;
        hasNetwork()
          .then((online: boolean) => {
            if (!online) {
              this.offlineHint = '当前处于离线状态';
            }
          })
          .catch(() => {});
      });
  }

  private loadMore(): void {
    if (this.showFavorites || this.isLoadingMore || this.nextPage < 0 ||
      this.loadState === LOAD_LOADING || this.loadState === LOAD_ERROR) {
      return;
    }
    this.loadFeed(false);
  }

  private switchChannel(id: string): void {
    if (this.activeChannel === id && !this.showFavorites) {
      return;
    }
    this.activeChannel = id;
    this.showFavorites = false;
    this.items = [];
    this.nextPage = -1;
    this.note = '';
    this.offlineHint = '';
    this.loadState = LOAD_LOADING;
    this.loadFeed(true);
  }

  private toggleMode(): void {
    if (this.showFavorites) {
      this.showFavorites = false;
      this.items = [];
      this.loadState = LOAD_LOADING;
      this.loadFeed(true);
    } else {
      this.showFavorites = true;
      this.items = [];
      this.loadState = LOAD_LOADING;
      this.loadFavorites();
    }
  }

  private toggleFavorite(item: FeedItem): void {
    JandanApi.favoritesToggle(item)
      .then((result: ToggleResult) => {
        if (result.favorite) {
          if (this.favoriteIds.indexOf(item.id) < 0) {
            this.favoriteIds = this.favoriteIds.concat([item.id]);
          }
        } else {
          this.favoriteIds = this.favoriteIds.filter((id: string): boolean => id !== item.id);
        }
        if (this.showFavorites) {
          this.loadFavorites();
        }
      })
      .catch((e: Object) => toast(errorMessage(e)));
  }

  private toggleDark(): void {
    const dark = !this.isDark;
    this.isDark = dark;
    AppStorage.set('isDark', dark);
    this.applyDarkMode(dark);
  }

  private clearCache(): void {
    JandanApi.cacheClear()
      .then((info: CacheInfo) => {
        toast('缓存已清理，释放 ' + bytesText(info.imageBytes));
      })
      .catch((e: Object) => toast(errorMessage(e)));
  }

  private openViewer(urls: string[], index: number): void {
    if (urls.length === 0) {
      return;
    }
    this.viewerUrls = urls;
    this.viewerIndex = index;
  }

  private openDetail(item: FeedItem): void {
    this.detailItem = item;
    this.navStack.pushPath({ name: 'detail' });
  }

  /** Original channel page, used only when the Rust parser cannot serve data. */
  private currentChannelUrl(): string {
    const base: string = 'https://jandan.net';
    if (this.showFavorites) {
      return base;
    }
    for (const ch of this.channels) {
      if (ch.id === this.activeChannel) {
        return ch.path.length === 0 || ch.path === '/' ? base : base + ch.path;
      }
    }
    return base;
  }

  /** Target board for 我要投稿, following the active channel (news -> 无聊图). */
  private submitPostId(): string {
    for (const ch of this.channels) {
      if (ch.id === this.activeChannel && ch.pageId.length > 0) {
        return ch.pageId;
      }
    }
    if (this.activeChannel === 'girls') {
      return '108629';
    }
    if (this.activeChannel === 'treehole') {
      return '102312';
    }
    return '26402';
  }

  private openSubmit(): void {
    this.navStack.pushPath({ name: 'submit' });
  }

  private openWeb(url: string): void {
    if (url.length === 0) {
      toast('该内容没有网页地址');
      return;
    }
    this.webUrl = url;
    this.navStack.pushPath({ name: 'web' });
  }

  aboutToAppear(): void {
    AppStorage.setOrCreate('isDark', false);
    this.isWide = this.wideListener.matches;
    this.wideListener.on('change', this.onWidthChange);
    this.loadChannels();
    this.refreshFavoriteIds();
    this.loadFeed(true);
    JandanApi.authUser(false)
      .then((user: UserInfo) => {
        this.currentUser = user;
      })
      .catch(() => {});
    JandanApi.settingsGet()
      .then((settings: AppSettings) => {
        this.isDark = settings.darkMode;
        this.applyDarkMode(settings.darkMode);
      })
      .catch(() => {});
  }

  aboutToDisappear(): void {
    this.wideListener.off('change', this.onWidthChange);
  }

  @Builder
  pageMap(name: string) {
    if (name === 'detail') {
      NavDestination() {
        DetailView({
          item: this.detailItem,
          user: this.currentUser,
          onOpenViewer: (urls: string[], index: number) => {
            this.openViewer(urls, index);
          },
          onOpenWeb: () => this.openWeb(this.detailItem.url),
          onOpenLogin: () => this.navStack.pushPath({ name: 'login' })
        })
      }
      .title('详情')
    } else if (name === 'web') {
      NavDestination() {
        WebFallback({ url: this.webUrl, title: '原网页' })
      }
      .title('原网页')
    } else if (name === 'login') {
      NavDestination() {
        LoginView({
          user: this.currentUser,
          onUserChange: (user: UserInfo) => {
            this.currentUser = user;
          },
          onOpenWeb: (url: string) => this.openWeb(url)
        })
      }
      .title(this.currentUser.id > 0 ? '我的账号' : '登录煎蛋')
    } else if (name === 'submit') {
      NavDestination() {
        SubmitView({
          user: this.currentUser,
          initialPostId: this.submitPostId()
        })
      }
      .title('我要投稿')
    }
  }

  @Builder
  toolBar() {
    Row() {
      Text('煎蛋')
        .fontSize(20)
        .fontWeight(FontWeight.Bold)
        .fontColor(this.colors().text)
      Blank()
      Text(this.currentUser.id > 0 ? this.currentUser.nickname : '登录')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .constraintSize({ maxWidth: 96 })
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.navStack.pushPath({ name: 'login' }))
      Text('投稿')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.openSubmit())
      Text(this.showFavorites ? '浏览' : '收藏')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.toggleMode())
      Text('刷新')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.loadFeed(true))
      Text(this.isDark ? '日间' : '夜间')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.toggleDark())
      Text('清缓存')
        .fontSize(13)
        .fontColor(this.colors().subText)
        .padding({ left: 8, right: 8, top: 6, bottom: 6 })
        .onClick(() => this.clearCache())
    }
    .width('100%')
    .height(TOOLBAR_HEIGHT)
    .padding({ left: 16, right: 12 })
    .backgroundColor(this.colors().surface)
  }

  @Builder
  channelBar() {
    Scroll() {
      Row() {
        ForEach(this.channels, (ch: Channel) => {
          Text(ch.name)
            .fontSize(14)
            .fontWeight(this.activeChannel === ch.id && !this.showFavorites
              ? FontWeight.Medium : FontWeight.Normal)
            .fontColor(this.activeChannel === ch.id && !this.showFavorites
              ? this.colors().onAccent : this.colors().subText)
            .backgroundColor(this.activeChannel === ch.id && !this.showFavorites
              ? this.colors().accent : this.colors().chip)
            .borderRadius(16)
            .padding({ left: 14, right: 14, top: 7, bottom: 7 })
            .margin({ right: 8 })
            .onClick(() => this.switchChannel(ch.id))
        }, (ch: Channel) => ch.id)
      }
      .padding({ left: 16, right: 16 })
    }
    .scrollable(ScrollDirection.Horizontal)
    .scrollBar(BarState.Off)
    .width('100%')
    .height(48)
    .backgroundColor(this.colors().surface)
  }

  @Builder
  feedList() {
    Refresh({ refreshing: $$this.isRefreshing }) {
      List({ space: 10 }) {
        ForEach(this.items, (item: FeedItem) => {
          ListItem() {
            FeedCard({
              item: item,
              favorite: this.favoriteIds.indexOf(item.id) >= 0,
              onOpen: () => this.openDetail(item),
              onToggleFavorite: () => this.toggleFavorite(item),
              onOpenImage: (urls: string[], index: number) => this.openViewer(urls, index)
            })
          }
        }, (item: FeedItem) => item.id)

        if (!this.showFavorites) {
          ListItem() {
            Row() {
              if (this.isLoadingMore) {
                LoadingProgress().width(20).height(20).color(this.colors().accent)
              }
              Text(this.isLoadingMore
                ? '正在加载更多…'
                : (this.nextPage >= 0 ? '上拉加载更多' : '已经到底啦'))
                .fontSize(12)
                .fontColor(this.colors().subText)
                .margin({ left: 8 })
            }
            .width('100%')
            .height(52)
            .justifyContent(FlexAlign.Center)
          }
        }
      }
      .cachedCount(6)
      .scrollBar(BarState.Off)
      .width('100%')
      .height('100%')
      .padding({ left: 12, right: 12, top: 10, bottom: 20 })
      .onReachEnd(() => this.loadMore())
    }
    .onRefreshing(() => this.loadFeed(true))
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Navigation(this.navStack) {
        Column() {
          this.toolBar()
          this.channelBar()

          if (this.offlineHint.length > 0 || this.note.length > 0) {
            Text(this.offlineHint.length > 0 ? this.offlineHint : this.note)
              .fontSize(12)
              .fontColor(this.colors().accent)
              .width('100%')
              .padding({ left: 16, right: 16, top: 6, bottom: 6 })
              .backgroundColor(this.colors().chip)
          }

          if (this.items.length === 0 && this.loadState !== LOAD_IDLE) {
            StateView({
              state: this.loadState,
              message: this.loadState === LOAD_EMPTY
                ? (this.showFavorites ? '还没有收藏任何内容' : this.note)
                : this.errorMsg,
              webHint: this.loadState === LOAD_ERROR ? '用网页打开本频道' : '',
              onRetry: () => this.loadFeed(true),
              onOpenWeb: () => this.openWeb(this.currentChannelUrl())
            })
          } else {
            this.feedList()
          }
        }
        .width('100%')
        .height('100%')
        .backgroundColor(this.colors().bg)
      }
      .title('煎蛋')
      .mode(this.isWide ? NavigationMode.Split : NavigationMode.Stack)
      .navBarWidth(this.isWide ? '40%' : '100%')
      .navDestination(this.pageMap)
      .hideTitleBar(false)
      .backgroundColor(this.colors().bg)

      if (this.viewerUrls.length > 0) {
        ImageViewer({
          urls: this.viewerUrls,
          index: this.viewerIndex,
          onClose: () => { this.viewerUrls = []; }
        })
      }
    }
    .width('100%')
    .height('100%')
  }
}
