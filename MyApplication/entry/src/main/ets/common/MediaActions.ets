import { common } from '@kit.AbilityKit';
import { fileIo, fileUri } from '@kit.CoreFileKit';
import { photoAccessHelper } from '@kit.MediaLibraryKit';
import { uniformTypeDescriptor } from '@kit.ArkData';
import { systemShare } from '@kit.ShareKit';

export const SAVE_SAVED: string = 'saved';
export const SAVE_CANCELLED: string = 'cancelled';
export const SAVE_FAILED: string = 'failed';

/** The Rust core already stores cached images with a valid extension. */
export function imageExtensionOf(path: string): string {
  const slashAt: number = path.lastIndexOf('/');
  const dotAt: number = path.lastIndexOf('.');
  if (dotAt >= 0 && dotAt > slashAt) {
    const ext: string = path.substring(dotAt + 1).toLowerCase();
    if (ext === 'png' || ext === 'gif' || ext === 'webp' || ext === 'avif' || ext === 'jpg') {
      return ext;
    }
  }
  return 'jpg';
}

/**
 * Saves a sandbox image into the system gallery. Uses the dialog-authorized
 * `showAssetsCreationDialog` flow, so no `WRITE_IMAGEVIDEO` permission or
 * SaveButton is required: the user confirms once in a system popup and the
 * returned URI list is used to copy the cached bytes into the gallery asset.
 */
export async function saveImageToGallery(context: common.UIAbilityContext,
  sandboxPath: string): Promise<string> {
  const helper: photoAccessHelper.PhotoAccessHelper =
    photoAccessHelper.getPhotoAccessHelper(context);
  const extension: string = imageExtensionOf(sandboxPath);
  const creationConfigs: photoAccessHelper.PhotoCreationConfig[] = [{
    title: 'jandan_' + Date.now().toString(),
    fileNameExtension: extension,
    photoType: photoAccessHelper.PhotoType.IMAGE
  }];
  const destUris: string[] = await helper.showAssetsCreationDialog([sandboxPath], creationConfigs);
  if (destUris.length === 0) {
    return SAVE_CANCELLED;
  }
  let srcFile: fileIo.File | undefined = undefined;
  let destFile: fileIo.File | undefined = undefined;
  try {
    destFile = await fileIo.open(destUris[0], fileIo.OpenMode.WRITE_ONLY);
    srcFile = await fileIo.open(sandboxPath, fileIo.OpenMode.READ_ONLY);
    await fileIo.copyFile(srcFile.fd, destFile.fd);
    return SAVE_SAVED;
  } catch (e) {
    return SAVE_FAILED;
  } finally {
    if (srcFile !== undefined) {
      fileIo.closeSync(srcFile);
    }
    if (destFile !== undefined) {
      fileIo.closeSync(destFile);
    }
  }
}

/**
 * Opens the system share panel for a sandbox image. The panel lists every
 * installed app that accepts the image UTD type (WeChat, QQ, ...), so the
 * user picks the target chat themselves.
 */
export async function shareImage(context: common.UIAbilityContext,
  sandboxPath: string, title: string): Promise<void> {
  const extension: string = imageExtensionOf(sandboxPath);
  const record: systemShare.SharedRecord = {
    utd: uniformTypeDescriptor.getUniformDataTypeByFilenameExtension(
      '.' + extension, uniformTypeDescriptor.UniformDataType.IMAGE),
    uri: fileUri.getUriFromPath(sandboxPath),
    title: title
  };
  const data: systemShare.SharedData = new systemShare.SharedData(record);
  const controller: systemShare.ShareController = new systemShare.ShareController(data);
  await controller.show(context, {
    selectionMode: systemShare.SelectionMode.SINGLE,
    previewMode: systemShare.SharePreviewMode.DETAIL
  });
}
