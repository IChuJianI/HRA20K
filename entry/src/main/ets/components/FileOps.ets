// The Options Advanced page's imports and exports.
//
// The engine writes a request to `vera20k.fileop` in the app's data folder,
// its first line naming the operation. This module takes the request, runs
// the system picker, and moves the bytes; a returned message is what the
// page toasts. Saves travel as one zip archive; audio and movies arrive as
// picked folders whose files are recognised by extension.

import { common } from '@kit.AbilityKit';
import { fileIo, fileUri, picker, WriteOptions } from '@kit.CoreFileKit';
import { BusinessError, zlib } from '@kit.BasicServicesKit';

const COPY_CHUNK_BYTES: number = 1024 * 1024;
const DOWNLOAD_URI: string = 'file://docs/storage/Users/currentUser/Download';
const SAVES_DIR_NAME: string = 'saves';
const GAME_DIR_NAME: string = 'Game';
const TEMP_DIR_NAME: string = 'fileop';
const EXPORT_ZIP_NAME: string = 'VERA20K-saves.zip';
const SAVE_SUFFIXES: Array<string> = ['.sav', '.bin'];
const AUDIO_SUFFIXES: Array<string> = ['.aud', '.wav', '.opus'];
const MOVIE_SUFFIXES: Array<string> = ['.bik'];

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

/// The sandbox path behind a picked document URI. False when the URI has
/// none; folder enumeration needs the path, not the grant.
function documentPath(uri: string): string {
  if (!uri.startsWith('file://')) {
    return uri;
  }
  try {
    return new fileUri.FileUri(uri).path;
  } catch {
    return '';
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

function removeQuietly(path: string): void {
  try {
    if (fileIo.accessSync(path)) {
      fileIo.rmdirSync(path);
    }
  } catch {
  }
}

/// Every file under `root` whose lower-cased name ends with one of
/// `suffixes`, appended to `found` in listing order.
function collectFiles(root: string, suffixes: Array<string>, found: Array<string>): void {
  let names: Array<string> = [];
  try {
    names = fileIo.listFileSync(root);
  } catch {
    return;
  }
  for (let i = 0; i < names.length; i++) {
    const path = joinPath(root, names[i]);
    let isDir = false;
    try {
      isDir = fileIo.statSync(path).isDirectory();
    } catch {
      continue;
    }
    if (isDir) {
      collectFiles(path, suffixes, found);
      continue;
    }
    const lower = names[i].toLowerCase();
    for (let j = 0; j < suffixes.length; j++) {
      if (lower.endsWith(suffixes[j])) {
        found.push(path);
        break;
      }
    }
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

async function pickFolder(context: common.Context): Promise<string> {
  const documentPicker = new picker.DocumentViewPicker(context);
  const options = new picker.DocumentSelectOptions();
  options.maxSelectNumber = 1;
  options.selectMode = picker.DocumentSelectMode.FOLDER;
  options.defaultFilePathUri = DOWNLOAD_URI;
  const uris = await documentPicker.select(options);
  return uris.length > 0 ? uris[0] : '';
}

/// Reads through the granted URI first; its plain path is the fallback for
/// files reached without a document grant.
async function copyFile(source: string, target: string): Promise<number> {
  const candidates: Array<string> = [];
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

/// Copies every file `collectFiles` finds under `root` into `folder` under
/// its own name; returns how many moved.
async function copyFound(
  files: Array<string>,
  folder: string
): Promise<number> {
  let copied: number = 0;
  for (let i = 0; i < files.length; i++) {
    await copyFile(files[i], joinPath(folder, baseName(files[i])));
    copied += 1;
  }
  return copied;
}

/// Picks a zip archive of saves, unpacks it in the app's scratch folder and
/// copies every .sav/.bin inside it into the save folder.
async function importSaveArchive(
  context: common.Context,
  filesDir: string
): Promise<FileOpResult> {
  const uri = await pickOneFile(context, '存档压缩包', '.zip,.ZIP');
  if (uri.length === 0) {
    return { ok: true, message: '' };
  }
  const scratch = joinPath(filesDir, TEMP_DIR_NAME);
  ensureDir(scratch);
  const zipCopy = joinPath(scratch, 'import.zip');
  const unzipDir = joinPath(scratch, 'unzip');
  removeQuietly(zipCopy);
  removeQuietly(unzipDir);
  ensureDir(unzipDir);
  try {
    await copyFile(uri, zipCopy);
    const options: zlib.Options = {};
    await zlib.decompressFile(zipCopy, unzipDir, options);
    const found: Array<string> = [];
    collectFiles(unzipDir, SAVE_SUFFIXES, found);
    if (found.length === 0) {
      return { ok: false, message: '压缩包里没有 .sav 或 .bin 存档文件' };
    }
    const saves = joinPath(filesDir, SAVES_DIR_NAME);
    ensureDir(saves);
    const copied = await copyFound(found, saves);
    return {
      ok: true,
      message: '已导入 ' + copied + ' 个存档（重启后出现在“载入游戏”里）'
    };
  } finally {
    removeQuietly(zipCopy);
    removeQuietly(unzipDir);
  }
}

/// Packs the save folder into a zip archive and writes it where the player
/// chooses.
async function exportSaves(
  context: common.Context,
  filesDir: string
): Promise<FileOpResult> {
  const saves = joinPath(filesDir, SAVES_DIR_NAME);
  if (!fileIo.accessSync(saves)) {
    return { ok: false, message: '还没有存档可以导出' };
  }
  const found: Array<string> = [];
  collectFiles(saves, SAVE_SUFFIXES, found);
  if (found.length === 0) {
    return { ok: false, message: '存档文件夹还是空的，没有可以导出的存档' };
  }
  const scratch = joinPath(filesDir, TEMP_DIR_NAME);
  ensureDir(scratch);
  const zipPath = joinPath(scratch, EXPORT_ZIP_NAME);
  removeQuietly(zipPath);
  try {
    const options: zlib.Options = {};
    options.level = zlib.CompressLevel.COMPRESS_LEVEL_DEFAULT_COMPRESSION;
    await zlib.compressFile(saves, zipPath, options);
    const documentPicker = new picker.DocumentViewPicker(context);
    const saveOptions = new picker.DocumentSaveOptions();
    saveOptions.newFileNames = [EXPORT_ZIP_NAME];
    saveOptions.defaultFilePathUri = DOWNLOAD_URI;
    const uris = await documentPicker.save(saveOptions);
    if (uris.length === 0) {
      return { ok: true, message: '' };
    }
    await copyFile(zipPath, uris[0]);
    return { ok: true, message: '已把 ' + found.length + ' 个存档打包导出为 ' + EXPORT_ZIP_NAME };
  } finally {
    removeQuietly(zipPath);
  }
}

/// Picks a folder and copies every file inside it with one of `suffixes`
/// into the game folder.
async function importFolderInto(
  context: common.Context,
  filesDir: string,
  suffixes: Array<string>,
  kind: string
): Promise<FileOpResult> {
  const uri = await pickFolder(context);
  if (uri.length === 0) {
    return { ok: true, message: '' };
  }
  const root = documentPath(uri);
  if (root.length === 0) {
    return { ok: false, message: '无法读取所选文件夹的位置' };
  }
  const found: Array<string> = [];
  collectFiles(root, suffixes, found);
  if (found.length === 0) {
    return { ok: false, message: '所选文件夹里没有找到 ' + suffixes.join(' / ') + ' 文件' };
  }
  const target = gameDir(filesDir);
  ensureDir(target);
  const copied = await copyFound(found, target);
  return { ok: true, message: '已导入 ' + copied + ' 个' + kind + '文件（重启游戏后生效）' };
}

/// Runs one request, named by its first line.
export async function runFileOp(
  context: common.Context,
  filesDir: string,
  op: string
): Promise<FileOpResult> {
  try {
    if (op === 'save-in') {
      return await importSaveArchive(context, filesDir);
    }
    if (op === 'save-out') {
      return await exportSaves(context, filesDir);
    }
    if (op === 'audio-in') {
      return await importFolderInto(context, filesDir, AUDIO_SUFFIXES, '音频');
    }
    if (op === 'movie-in') {
      return await importFolderInto(context, filesDir, MOVIE_SUFFIXES, '动画');
    }
    return { ok: false, message: '未知的文件操作：' + op };
  } catch (error) {
    return { ok: false, message: '操作失败：' + describeError(error as BusinessError) };
  }
}
