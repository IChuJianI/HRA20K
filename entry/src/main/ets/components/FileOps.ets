// The Options Advanced section's imports and exports.
//
// The engine writes a request to `vera20k.fileop` in the app's data folder:
// its first line names the operation, its second line the file an export
// concerns. This module takes the request, runs the system picker, and moves
// the bytes; a returned message is what the page toasts.

import { common } from '@kit.AbilityKit';
import { fileIo, fileUri, picker, WriteOptions } from '@kit.CoreFileKit';
import { BusinessError } from '@kit.BasicServicesKit';

const COPY_CHUNK_BYTES: number = 1024 * 1024;
const DOWNLOAD_URI: string = 'file://docs/storage/Users/currentUser/Download';
const SAVES_DIR_NAME: string = 'saves';
const GAME_DIR_NAME: string = 'Game';

export interface FileOpResult {
  ok: boolean;
  message: string;
}

function describeError(error: BusinessError): string {
  if (Number.isInteger(error.code) && error.code !== 0) {
    return error.message + '（错误码 ' + error.code + '）';
  }
  return error.message;
}

function baseName(name: string): string {
  const slash = Math.max(name.lastIndexOf('/'), name.lastIndexOf('\\'));
  return slash >= 0 ? name.substring(slash + 1) : name;
}

function displayName(uri: string): string {
  const name = baseName(uri);
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
}

function joinPath(folder: string, name: string): string {
  return folder.endsWith('/') ? folder + name : folder + '/' + name;
}

/// The game folder config.toml's `[paths] ra2_dir` names, when it is set.
function configuredGameDir(filesDir: string): string {
  let text = '';
  try {
    text = fileIo.readTextSync(filesDir + '/config.toml');
  } catch {
    return '';
  }
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim();
    if (!line.startsWith('ra2_dir')) {
      continue;
    }
    const equals = line.indexOf('=');
    if (equals < 0) {
      continue;
    }
    let value = line.substring(equals + 1).trim();
    if (value.length >= 2 && value.startsWith('"') && value.endsWith('"')) {
      value = value.substring(1, value.length - 1);
    }
    return value;
  }
  return '';
}

/// The folder the game reads loose files from: config.toml's pick, or the
/// default import folder.
function gameDir(filesDir: string): string {
  const configured = configuredGameDir(filesDir);
  if (configured.length === 0) {
    return joinPath(filesDir, GAME_DIR_NAME);
  }
  return configured.startsWith('/') ? configured : joinPath(filesDir, configured);
}

function ensureDir(dir: string): void {
  if (!fileIo.accessSync(dir)) {
    fileIo.mkdirSync(dir, true);
  }
}

async function pickOneFile(
  context: common.Context,
  description: string,
  suffixFilter: string
): Promise<string> {
  const documentPicker = new picker.DocumentViewPicker(context);
  const options = new picker.DocumentSelectOptions();
  options.maxSelectNumber = 1;
  options.selectMode = picker.DocumentSelectMode.FILE;
  options.fileSuffixFilters = [description + '|' + suffixFilter];
  options.defaultFilePathUri = DOWNLOAD_URI;
  const uris = await documentPicker.select(options);
  return uris.length > 0 ? uris[0] : '';
}

/// Reads through the granted URI first; its plain path is the fallback for
/// files reached without a document grant.
async function copyFile(source: string, target: string): Promise<number> {
  const candidates: string[] = [];
  if (source.startsWith('file://')) {
    candidates.push(source);
    try {
      const path = new fileUri.FileUri(source).path;
      if (path.length > 0) {
        candidates.push(path);
      }
    } catch {
    }
  } else {
    candidates.push(source);
  }
  let firstError: Error = new Error('没有可读取的来源：' + source);
  for (let i = 0; i < candidates.length; i++) {
    try {
      return await copyThrough(candidates[i], target);
    } catch (error) {
      if (i === 0) {
        firstError = error as Error;
      }
    }
  }
  throw firstError;
}

async function copyThrough(source: string, target: string): Promise<number> {
  const buffer = new ArrayBuffer(COPY_CHUNK_BYTES);
  const src = fileIo.openSync(source, fileIo.OpenMode.READ_ONLY);
  let dst: fileIo.File | undefined = undefined;
  try {
    dst = fileIo.openSync(target,
      fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.TRUNC);
    let total: number = 0;
    while (true) {
      const read = await fileIo.read(src.fd, buffer);
      if (read <= 0) {
        break;
      }
      const options: WriteOptions = { length: read };
      await fileIo.write(dst.fd, buffer, options);
      total += read;
    }
    return total;
  } finally {
    fileIo.closeSync(src);
    if (dst !== undefined) {
      fileIo.closeSync(dst);
    }
  }
}

/// Picks one file and copies it to `folder` under its own name.
async function importInto(
  context: common.Context,
  description: string,
  suffixFilter: string,
  folder: string,
  unchangedHint: string
): Promise<FileOpResult> {
  const uri = await pickOneFile(context, description, suffixFilter);
  if (uri.length === 0) {
    return { ok: true, message: '' };
  }
  const name = displayName(uri);
  if (name.length === 0) {
    return { ok: false, message: '无法读取所选文件的名称' };
  }
  ensureDir(folder);
  await copyFile(uri, joinPath(folder, name));
  return { ok: true, message: '已导入：' + name + unchangedHint };
}

async function exportSave(
  context: common.Context,
  filesDir: string,
  file: string
): Promise<FileOpResult> {
  if (file.length === 0 || baseName(file) !== file) {
    return { ok: false, message: '存档名称无效' };
  }
  const source = joinPath(joinPath(filesDir, SAVES_DIR_NAME), file);
  if (!fileIo.accessSync(source)) {
    return { ok: false, message: '存档不存在：' + file };
  }
  const documentPicker = new picker.DocumentViewPicker(context);
  const options = new picker.DocumentSaveOptions();
  options.newFileNames = [file];
  options.defaultFilePathUri = DOWNLOAD_URI;
  const uris = await documentPicker.save(options);
  if (uris.length === 0) {
    return { ok: true, message: '' };
  }
  await copyFile(source, uris[0]);
  return { ok: true, message: '已导出：' + file };
}

/// Runs one request: `op` names it, `arg` is the export's file name.
export async function runFileOp(
  context: common.Context,
  filesDir: string,
  op: string,
  arg: string
): Promise<FileOpResult> {
  try {
    if (op === 'save-in') {
      return await importInto(context, '存档文件', '.bin,.BIN,.sav,.SAV',
        joinPath(filesDir, SAVES_DIR_NAME), '（重启后出现在“载入游戏”里）');
    }
    if (op === 'audio-in') {
      return await importInto(context, '音频文件', '.opus,.OPUS',
        gameDir(filesDir), '（重启游戏后生效）');
    }
    if (op === 'movie-in') {
      return await importInto(context, '动画文件', '.bik,.BIK',
        gameDir(filesDir), '（重启游戏后生效）');
    }
    if (op === 'save-out') {
      return await exportSave(context, filesDir, arg);
    }
    return { ok: false, message: '未知的文件操作：' + op };
  } catch (error) {
    return { ok: false, message: '操作失败：' + describeError(error as BusinessError) };
  }
}
