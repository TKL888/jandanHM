import { connection } from '@kit.NetworkKit';
import { promptAction } from '@kit.ArkUI';
import { CoreError } from './Bridge';

export const LOAD_IDLE: number = 0;
export const LOAD_LOADING: number = 1;
export const LOAD_ERROR: number = 2;
export const LOAD_EMPTY: number = 3;

export async function hasNetwork(): Promise<boolean> {
  try {
    const handle = await connection.getDefaultNet();
    return handle !== undefined && handle !== null;
  } catch (e) {
    // If the query itself fails, let the real request decide; this avoids a
    // false "offline" state on devices where the API is restricted.
    return true;
  }
}

export function errorMessage(e: Object): string {
  if (e instanceof CoreError) {
    return e.message;
  }
  const text = String(e);
  if (text.length > 120) {
    return text.substring(0, 120);
  }
  return text;
}

export function toast(message: string): void {
  try {
    const options: promptAction.ShowToastOptions = { message: message, duration: 1800 };
    promptAction.showToast(options);
  } catch (e) {
    // Toast is best-effort only.
  }
}

export function countText(value: number): string {
  if (value >= 10000) {
    return (value / 10000).toFixed(1) + '万';
  }
  return value.toString();
}

export function bytesText(value: number): string {
  if (value >= 1024 * 1024) {
    return (value / (1024 * 1024)).toFixed(1) + ' MB';
  }
  if (value >= 1024) {
    return (value / 1024).toFixed(1) + ' KB';
  }
  return value + ' B';
}
