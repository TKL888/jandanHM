// Pure-ArkTS fallback used only when libjandan_core.so cannot be loaded
// (DevEco Previewer runs on the PC, does not execute UIAbility lifecycles and
// does not package custom NAPI libraries). On a device/emulator the native
// module is present and this file is never used.

import {
  AnonymousStatus, AppSettings, ArticleDetail, CacheInfo, CaptchaChallenge, Channel,
  CommentItem, CommentPage, ContainsResult, ContentBlock, FeedItem, FeedPage,
  fallbackChannels, ImageResult, PublishResult, RequestParams, ToggleResult,
  UploadFileResult, UserInfo, VoteResult
} from './Models';

const TITLES: string[] = [
  '今天下班路上遇到的一件小事',
  '关于咖啡和早起的一些碎碎念',
  '有人把旧键盘改造成了小夜灯',
  '周末整理房间翻出来的老照片',
  '一只坚持坐在纸箱里的猫',
  '分享几个让通勤没那么难熬的办法'
];

const SUMMARIES: string[] = [
  '预览器里显示的是内置演示内容，用来检查布局、配色与交互。',
  '真机或模拟器上会由 Rust 核心抓取并解析煎蛋网的真实列表。',
  '下拉可以刷新，上拉还能再加载一页，点标题进入详情页。',
  '收藏、夜间模式、清缓存这些按钮在演示模式下同样可以点击。',
  '图片下载与缓存依赖 Native 层，预览器里不会展示网络图片。',
  '切换到不同频道可以看到列表内容随之变化。'
];

function makeItem(index: number, channel: string, page: number): FeedItem {
  const item: FeedItem = {
    id: 'demo-' + channel + '-' + page.toString() + '-' + index.toString(),
    title: TITLES[index % TITLES.length],
    summary: SUMMARIES[index % SUMMARIES.length],
    url: '',
    thumbnail: '',
    images: [],
    author: '煎蛋',
    date: '11-09',
    commentCount: 12 + index * 3,
    likes: 30 + index * 5,
    dislikes: 1,
    channelId: channel,
    kind: 'article',
    commentId: 'demo-' + channel + '-' + index.toString(),
    commentKind: 'post',
    topComment: '热评占位：预览器只渲染界面，不代表真实站点内容。',
    tags: ['演示', channel === 'news' ? '新鲜事' : '煎蛋']
  };
  return item;
}

function makeDetail(item: FeedItem): ArticleDetail {
  const blocks: ContentBlock[] = [
    { kind: 'paragraph', text: item.title + '。这是一段用于预览排版效果的正文，真机上会被 Rust 解析出的正文块替换。', url: '' },
    { kind: 'heading', text: '小标题示例', url: '' },
    { kind: 'paragraph', text: item.summary, url: '' },
    { kind: 'quote', text: '引用样式在夜间模式下也会一并切换配色。', url: '' },
    { kind: 'paragraph', text: '向下滚动可以看到评论列表与加载更多按钮。', url: '' }
  ];
  const detail: ArticleDetail = {
    id: item.id,
    title: item.title,
    author: item.author,
    date: item.date,
    url: item.url,
    blocks: blocks,
    images: [],
    commentId: item.commentId,
    commentKind: item.commentKind,
    commentCount: item.commentCount,
    topComment: item.topComment,
    fromCache: false
  };
  return detail;
}

function makeComments(): CommentItem[] {  const list: CommentItem[] = [
    {
      id: 'demo-c1', author: '观众甲', date: '11-09 09:12',
      text: '预览器能看到界面就说明布局没问题了。',
      images: [], avatar: '', likes: 24, dislikes: 0, subCount: 2, location: ''
    },
    {
      id: 'demo-c2', author: '观众乙', date: '11-09 10:03',
      text: '真机上记得连网，Rust 核心会去抓真实数据。',
      images: [], avatar: '', likes: 17, dislikes: 1, subCount: 0, location: ''
    }
  ];
  return list;
}

interface VerifiedResult {
  verified: boolean;
}

export class DemoBackend {
  private static favorites: FeedItem[] = [];
  private static guestVerified: boolean = false;
  private static user: UserInfo = { id: 0, nickname: '', membership: 0, avatarRef: '' };
  private static settings: AppSettings = {
    darkMode: false,
    wifiOnly: false,
    imageQuality: 'auto',
    fontScale: 1.0,
    maxImageCacheMb: 128
  };

  static call<T>(method: string, params: RequestParams): T {
    switch (method) {
      case 'channels': {
        const list: Channel[] = fallbackChannels();
        return list as T;
      }
      case 'feed': {
        const channel: string = params.channel === undefined ? 'news' : params.channel;
        const page: number = params.page === undefined ? 0 : params.page;
        const items: FeedItem[] = [];
        for (let i = 0; i < 6; i++) {
          items.push(makeItem(i, channel, page));
        }
        const result: FeedPage = {
          channelId: channel,
          items: items,
          nextPage: page < 1 ? page + 1 : -1,
          hasMore: page < 1,
          fromCache: false,
          stale: false,
          note: '预览器演示数据 · 真机/模拟器使用 Rust 核心'
        };
        return result as T;
      }
      case 'detail': {
        const item: FeedItem = params.item === undefined ? makeItem(0, 'news', 0) : params.item;
        const result: ArticleDetail = makeDetail(item);
        return result as T;
      }
      case 'comments': {
        const result: CommentPage = {
          items: makeComments(), nextPage: -1, hasMore: false, note: ''
        };
        return result as T;
      }
      case 'image': {
        const result: ImageResult = {
          url: params.url === undefined ? '' : params.url,
          path: '', cached: false, bytes: 0, mime: 'image/jpeg'
        };
        return result as T;
      }
      case 'favorites.list': {
        const list: FeedItem[] = DemoBackend.favorites;
        return list as T;
      }
      case 'favorites.toggle': {
        const item: FeedItem = params.item === undefined ? makeItem(0, 'news', 0) : params.item;
        const at: number = DemoBackend.favorites.findIndex(
          (saved: FeedItem): boolean => saved.id === item.id
        );
        if (at >= 0) {
          DemoBackend.favorites.splice(at, 1);
        } else {
          DemoBackend.favorites.push(item);
        }
        const result: ToggleResult = { favorite: at < 0 };
        return result as T;
      }
      case 'favorites.remove': {
        const id: string = params.id === undefined ? '' : params.id;
        DemoBackend.favorites = DemoBackend.favorites.filter(
          (saved: FeedItem): boolean => saved.id !== id
        );
        return new Object() as T;
      }
      case 'favorites.contains': {
        const id: string = params.id === undefined ? '' : params.id;
        const result: ContainsResult = {
          favorite: DemoBackend.favorites.some(
            (saved: FeedItem): boolean => saved.id === id
          )
        };
        return result as T;
      }
      case 'settings.get': {
        const result: AppSettings = DemoBackend.settings;
        return result as T;
      }
      case 'auth.captcha': {
        const result: CaptchaChallenge = {
          image: 'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIzMjAiIGhlaWdodD0iMTgwIj48cmVjdCB3aWR0aD0iMzIwIiBoZWlnaHQ9IjE4MCIgZmlsbD0iI2U4ZThlNCIvPjxjaXJjbGUgY3g9IjkwIiBjeT0iOTAiIHI9IjQyIiBmaWxsPSIjNGE5MGQ5Ii8+PHJlY3QgeD0iMTcwIiB5PSI0NiIgd2lkdGg9Ijg0IiBoZWlnaHQ9Ijg4IiBmaWxsPSIjZDk0YTRhIi8+PHBvbHlnb24gcG9pbnRzPSIyOTAsMTM0IDIzNiwxMzQgMjYzLDU4IiBmaWxsPSIjZjBhZDRlIi8+PC9zdmc+',
          prompt: '预览模式：点击图片任意位置即可通过验证',
          ttl: 120
        };
        return result as T;
      }
      case 'auth.captchaVerify': {
        return new Object() as T;
      }
      case 'auth.login': {
        const username: string = params.username === undefined ? '' : params.username;
        DemoBackend.user = {
          id: 1, nickname: username.length > 0 ? username : '演示用户',
          membership: 0, avatarRef: ''
        };
        const result: UserInfo = DemoBackend.user;
        return result as T;
      }
      case 'auth.user': {
        const result: UserInfo = DemoBackend.user;
        return result as T;
      }
      case 'auth.logout': {
        DemoBackend.user = { id: 0, nickname: '', membership: 0, avatarRef: '' };
        return new Object() as T;
      }
      case 'settings.set': {
        if (params.darkMode !== undefined) {
          DemoBackend.settings.darkMode = params.darkMode;
        }
        if (params.wifiOnly !== undefined) {
          DemoBackend.settings.wifiOnly = params.wifiOnly;
        }
        if (params.fontScale !== undefined) {
          DemoBackend.settings.fontScale = params.fontScale;
        }
        const result: AppSettings = DemoBackend.settings;
        return result as T;
      }
      case 'cache.info': {
        const result: CacheInfo = {
          imageCount: 0, imageBytes: 0, feedEntries: 6,
          favoriteCount: DemoBackend.favorites.length
        };
        return result as T;
      }
      case 'cache.clear': {
        const result: CacheInfo = {
          imageCount: 0, imageBytes: 0, feedEntries: 0,
          favoriteCount: DemoBackend.favorites.length
        };
        return result as T;
      }
      case 'ugc.anonymousStatus': {
        const result: AnonymousStatus = { valid: DemoBackend.guestVerified };
        return result as T;
      }
      case 'ugc.anonymousVerify': {
        DemoBackend.guestVerified = true;
        const verified: VerifiedResult = { verified: true };
        return verified as T;
      }
      case 'ugc.upload': {
        const result: UploadFileResult = {
          fileName: params.fileName === undefined ? 'demo.jpg' : params.fileName,
          url: 'https://img.jandan.net/mw1024/demo.jpg',
          thumbUrl: 'https://img.jandan.net/thumb180/demo.jpg',
          md5: 'demo',
          mw600: 'https://img.jandan.net/mw600/demo.jpg'
        };
        return result as T;
      }
      case 'ugc.publish': {
        const result: PublishResult = { commentId: 1, url: 'https://jandan.net/ugc' };
        return result as T;
      }
      case 'vote': {
        const result: VoteResult = { voted: true };
        return result as T;
      }
      case 'tucao.create': {
        const result: PublishResult = { commentId: 1, url: 'https://jandan.net/tucao' };
        return result as T;
      }
      default: {
        return new Object() as T;
      }
    }
  }
}
