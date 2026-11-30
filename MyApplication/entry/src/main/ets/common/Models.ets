// Mirrors the camelCase JSON produced by rust_core/src/model.rs.

export interface Channel {
  id: string;
  name: string;
  path: string;
  pageId: string;
  kind: string;
}

export interface FeedItem {
  id: string;
  title: string;
  summary: string;
  url: string;
  thumbnail: string;
  images: string[];
  author: string;
  date: string;
  commentCount: number;
  likes: number;
  dislikes: number;
  channelId: string;
  kind: string;
  commentId: string;
  commentKind: string;
  topComment: string;
  tags: string[];
}

export interface FeedPage {
  channelId: string;
  items: FeedItem[];
  nextPage: number;
  hasMore: boolean;
  fromCache: boolean;
  stale: boolean;
  note: string;
}

export interface ContentBlock {
  kind: string;
  text: string;
  url: string;
}

export interface ArticleDetail {
  id: string;
  title: string;
  author: string;
  date: string;
  url: string;
  blocks: ContentBlock[];
  images: string[];
  commentId: string;
  commentKind: string;
  commentCount: number;
  topComment: string;
  fromCache: boolean;
}

export interface CommentItem {
  id: string;
  author: string;
  date: string;
  text: string;
  images: string[];
  avatar: string;
  likes: number;
  dislikes: number;
  subCount: number;
  location: string;
}

export interface CommentPage {
  items: CommentItem[];
  nextPage: number;
  hasMore: boolean;
  note: string;
}

export interface AppSettings {
  darkMode: boolean;
  wifiOnly: boolean;
  imageQuality: string;
  fontScale: number;
  maxImageCacheMb: number;
}

export interface ImageResult {
  url: string;
  path: string;
  cached: boolean;
  bytes: number;
  mime: string;
}

export interface CacheInfo {
  imageCount: number;
  imageBytes: number;
  feedEntries: number;
  favoriteCount: number;
}

/**
 * Every payload passed to the Rust core. Declaring it explicitly satisfies
 * ArkTS's `arkts-no-untyped-obj-literals` rule at all call sites.
 */
export interface RequestParams {
  channel?: string;
  page?: number;
  refresh?: boolean;
  item?: FeedItem;
  url?: string;
  commentId?: string;
  commentKind?: string;
  full?: boolean;
  id?: string;
  darkMode?: boolean;
  wifiOnly?: boolean;
  imageQuality?: string;
  fontScale?: number;
  maxImageCacheMb?: number;
  username?: string;
  password?: string;
  x?: number;
  y?: number;
  path?: string;
  postId?: string;
  fileName?: string;
  mime?: string;
  author?: string;
  email?: string;
  content?: string;
  anonymous?: boolean;
  likeType?: string;
  dataType?: string;
}

export interface ToggleResult {
  favorite: boolean;
}

export interface ContainsResult {
  favorite: boolean;
}

export interface CaptchaChallenge {
  image: string;
  prompt: string;
  ttl: number;
}

export interface UserInfo {
  id: number;
  nickname: string;
  membership: number;
  avatarRef: string;
}

/** `ugc.anonymousStatus`: whether this (guest) session may upload already. */
export interface AnonymousStatus {
  valid: boolean;
}

/** `ugc.upload`: one stored file; `mw600` is the URL inserted into content. */
export interface UploadFileResult {
  fileName: string;
  url: string;
  thumbUrl: string;
  md5: string;
  mw600: string;
}

/** `ugc.publish`: id/url of the created comment when the site returns them. */
export interface PublishResult {
  commentId: number;
  url: string;
}

/** `vote`: acknowledgement of an OO/XX vote on a comment or tucao. */
export interface VoteResult {
  voted: boolean;
}

export function emptyUploadResult(): UploadFileResult {
  return { fileName: '', url: '', thumbUrl: '', md5: '', mw600: '' };
}

export function emptyUserInfo(): UserInfo {
  return { id: 0, nickname: '', membership: 0, avatarRef: '' };
}

export function emptyFeedItem(): FeedItem {
  return {
    id: '', title: '', summary: '', url: '', thumbnail: '', images: [],
    author: '', date: '', commentCount: 0, likes: 0, dislikes: 0,
    channelId: '', kind: 'article', commentId: '', commentKind: 'post',
    topComment: '', tags: []
  };
}

export function emptyArticleDetail(): ArticleDetail {
  return {
    id: '', title: '', author: '', date: '', url: '', blocks: [], images: [],
    commentId: '', commentKind: 'post', commentCount: 0, topComment: '',
    fromCache: false
  };
}

export function fallbackChannels(): Channel[] {
  return [
    { id: 'news', name: '新鲜事', path: '/', pageId: '', kind: 'html' },
    { id: 'pic', name: '无聊图', path: '/pic', pageId: '26402', kind: 'api' },
    { id: 'girls', name: '女装', path: '/beauty', pageId: '108629', kind: 'api' },
    { id: 'treehole', name: '树洞', path: '/treehole', pageId: '102312', kind: 'api' }
  ];
}
