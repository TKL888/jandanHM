import {
  AnonymousStatus, AppSettings, ArticleDetail, CacheInfo, CaptchaChallenge, Channel,
  CommentPage, ContainsResult, FeedItem, FeedPage, ImageResult, PublishResult,
  RequestParams, ToggleResult, UploadFileResult, UserInfo, VoteResult
} from './Models';
import { DemoBackend } from './DemoData';

interface NativeBinding {
  init: (dataDir: string) => boolean;
  call: (method: string, paramsJson: string) => Promise<string>;
}

let cachedBinding: NativeBinding | undefined = undefined;
let probeFinished: boolean = false;

/**
 * Load the NAPI library lazily instead of a top-level static import.
 * DevEco Previewer runs on the PC: it neither executes UIAbility lifecycles
 * nor packages custom .so libraries, so a static import would abort the whole
 * page module and leave a blank (dark) window. A failed probe falls back to
 * the in-memory demo backend so the UI still renders.
 */
function nativeBinding(): NativeBinding | undefined {
  if (probeFinished) {
    return cachedBinding;
  }
  probeFinished = true;
  try {
    const mod = loadNativeModule('libjandan_core.so') as NativeBinding;
    if (mod !== undefined && mod !== null &&
      mod.init !== undefined && mod.call !== undefined) {
      cachedBinding = mod;
    }
  } catch (e) {
    cachedBinding = undefined;
  }
  return cachedBinding;
}

export class CoreError extends Error {
  kind: string = '';
  retryable: boolean = false;

  constructor(kind: string, message: string, retryable: boolean) {
    super(message);
    this.kind = kind;
    this.retryable = retryable;
  }
}

interface ErrorPayload {
  kind: string;
  message: string;
  retryable: boolean;
}

interface ResponseEnvelope<T> {
  ok: boolean;
  data?: T;
  error?: ErrorPayload;
}

/**
 * Typed ArkTS facade over the Rust core. The whole native surface is a single
 * async `call(method, paramsJson)`, so adding a Rust method needs no C++ change.
 */
export class JandanApi {
  private static ready: boolean = false;

  static init(dataDir: string): boolean {
    const binding = nativeBinding();
    JandanApi.ready = binding === undefined ? false : binding.init(dataDir);
    return JandanApi.ready;
  }

  static isReady(): boolean {
    return JandanApi.ready;
  }

  static isPreviewMode(): boolean {
    return nativeBinding() === undefined;
  }

  static async call<T>(method: string, params: RequestParams = {}): Promise<T> {
    const binding = nativeBinding();
    if (binding === undefined) {
      return DemoBackend.call<T>(method, params);
    }
    if (!JandanApi.ready) {
      throw new CoreError('internal', '核心库未初始化', true);
    }
    const raw: string = await binding.call(method, JSON.stringify(params));
    const envelope = JSON.parse(raw) as ResponseEnvelope<T>;
    if (!envelope.ok || envelope.error !== undefined) {
      const error = envelope.error;
      throw new CoreError(
        error === undefined ? 'internal' : error.kind,
        error === undefined ? '核心库返回未知错误' : error.message,
        error === undefined ? true : error.retryable
      );
    }
    return envelope.data as T;
  }

  static channels(): Promise<Channel[]> {
    return JandanApi.call<Channel[]>('channels', {});
  }

  static feed(channel: string, page: number, refresh: boolean): Promise<FeedPage> {
    return JandanApi.call<FeedPage>('feed', { channel: channel, page: page, refresh: refresh });
  }

  static detail(item: FeedItem): Promise<ArticleDetail> {
    return JandanApi.call<ArticleDetail>('detail', { item: item, url: item.url });
  }

  static comments(commentId: string, commentKind: string, page: number): Promise<CommentPage> {
    return JandanApi.call<CommentPage>('comments', {
      commentId: commentId, commentKind: commentKind, page: page
    });
  }

  static image(url: string, full: boolean): Promise<ImageResult> {
    return JandanApi.call<ImageResult>('image', { url: url, full: full });
  }

  static favoritesList(): Promise<FeedItem[]> {
    return JandanApi.call<FeedItem[]>('favorites.list', {});
  }

  static favoritesToggle(item: FeedItem): Promise<ToggleResult> {
    return JandanApi.call<ToggleResult>('favorites.toggle', { item: item });
  }

  static favoritesRemove(id: string): Promise<Object> {
    return JandanApi.call<Object>('favorites.remove', { id: id });
  }

  static favoritesContains(id: string): Promise<ContainsResult> {
    return JandanApi.call<ContainsResult>('favorites.contains', { id: id });
  }

  static settingsGet(): Promise<AppSettings> {
    return JandanApi.call<AppSettings>('settings.get', {});
  }

  static settingsSet(patch: RequestParams): Promise<AppSettings> {
    return JandanApi.call<AppSettings>('settings.set', patch);
  }

  static cacheInfo(): Promise<CacheInfo> {
    return JandanApi.call<CacheInfo>('cache.info', {});
  }

  static cacheClear(): Promise<CacheInfo> {
    return JandanApi.call<CacheInfo>('cache.clear', {});
  }

  static authCaptcha(): Promise<CaptchaChallenge> {
    return JandanApi.call<CaptchaChallenge>('auth.captcha', {});
  }

  static authCaptchaVerify(x: number, y: number): Promise<Object> {
    return JandanApi.call<Object>('auth.captchaVerify', { x: x, y: y });
  }

  static authLogin(username: string, password: string): Promise<UserInfo> {
    return JandanApi.call<UserInfo>('auth.login', { username: username, password: password });
  }

  static authUser(refresh: boolean): Promise<UserInfo> {
    return JandanApi.call<UserInfo>('auth.user', { refresh: refresh });
  }

  static authLogout(): Promise<Object> {
    return JandanApi.call<Object>('auth.logout', {});
  }

  static ugcAnonymousStatus(): Promise<AnonymousStatus> {
    return JandanApi.call<AnonymousStatus>('ugc.anonymousStatus', {});
  }

  static ugcAnonymousVerify(): Promise<Object> {
    return JandanApi.call<Object>('ugc.anonymousVerify', {});
  }

  static ugcUpload(path: string, postId: string, fileName: string, mime: string):
    Promise<UploadFileResult> {
    return JandanApi.call<UploadFileResult>('ugc.upload', {
      path: path, postId: postId, fileName: fileName, mime: mime
    });
  }

  static ugcPublish(author: string, email: string, postId: string,
    content: string, anonymous: boolean): Promise<PublishResult> {
    return JandanApi.call<PublishResult>('ugc.publish', {
      author: author, email: email, postId: postId,
      content: content, anonymous: anonymous
    });
  }

  /** OO/XX vote; `likeType` is 'pos' | 'neg', `dataType` is 'comment' | 'tucao'. */
  static vote(commentId: string, likeType: string, dataType: string): Promise<VoteResult> {
    return JandanApi.call<VoteResult>('vote', {
      commentId: commentId, likeType: likeType, dataType: dataType
    });
  }

  /** Publishes a tucao on a comment; requires a logged-in member session. */
  static tucaoCreate(commentId: string, content: string): Promise<PublishResult> {
    return JandanApi.call<PublishResult>('tucao.create', {
      commentId: commentId, content: content
    });
  }
}
