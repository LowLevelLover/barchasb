// Asking for a newer release, from a server of the test in place of GitHub.
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import { App, PROGRAM, sleep, waitFor } from './driver';
import { texts } from './ui';

const { newerRelease, newerReleaseHint } = texts.topBar;
const VERSION: string = JSON.parse(
  readFileSync(join(import.meta.dirname, '../../package.json'), 'utf8'),
).version;
const OWN = createHash('sha256').update(readFileSync(PROGRAM)).digest('hex');
const OTHER = '0'.repeat(64);
const [major, minor] = VERSION.split('.').map(Number);
/** Newer than this program, but not in the order of the alphabet. */
const NEWER = `${major}.${minor + 10}.0`;

let app: App | undefined;
let server: Server | undefined;
afterEach(async () => {
  await app?.close();
  server?.close();
  app = server = undefined;
});

/** Starts the app with a server that gives this answer. Returns what was asked for. */
async function startWith(answer: string, { status = 200, variables = {}, folder = '' } = {}) {
  const asked: string[] = [];
  server = createServer((request, response) => {
    asked.push(request.url!);
    // GitHub too sends the program on to another address.
    if (request.url === '/latest.json') response.writeHead(302, { location: '/file' }).end();
    else response.writeHead(status).end(answer);
  });
  await new Promise<void>((resolve) => server!.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as AddressInfo;
  const address = `http://127.0.0.1:${port}/latest.json`;
  app = await App.start({ variables: { BARCHASB_LATEST: address, ...variables }, folder });
  return asked;
}

const latest = (version: string, checksum: string) => JSON.stringify({ version, checksum });
const shown = (version: string) => app!.count(`[title="${newerReleaseHint(version)}"]`);

/** Waits until the app has its answer, and checks that it shows nothing. */
async function showsNothing(asked: string[], version: string) {
  await waitFor(() => asked.includes('/file'), 'the question');
  await sleep(500);
  expect(await shown(version)).toBe(0);
  expect(await app!.count('[role="dialog"]')).toBe(0);
}

test('a newer release is shown, and a click opens its page in the browser', async () => {
  // A browser of the test: it writes down what it is to open.
  const folder = mkdtempSync(join(tmpdir(), 'barchasb-'));
  const browser = join(folder, 'browser');
  writeFileSync(browser, `#!/bin/sh\nprintf '%s' "$1" > '${folder}/opened'\n`);
  chmodSync(browser, 0o755);
  mkdirSync(join(folder, 'data/applications'), { recursive: true });
  mkdirSync(join(folder, 'config'));
  writeFileSync(
    join(folder, 'data/applications/browser.desktop'),
    `[Desktop Entry]\nType=Application\nName=Browser\nExec=${browser} %u\n`,
  );
  writeFileSync(
    join(folder, 'config/mimeapps.list'),
    '[Default Applications]\nx-scheme-handler/https=browser.desktop\n',
  );

  await startWith(latest(NEWER, OTHER), { folder });
  await app!.see(newerRelease(NEWER));
  await app!.click(`[title="${newerReleaseHint(NEWER)}"]`);
  const opened = join(folder, 'opened');
  await waitFor(() => existsSync(opened) && readFileSync(opened, 'utf8'), 'the browser');
  expect(readFileSync(opened, 'utf8')).toBe(
    'https://github.com/LowLevelLover/barchasb/releases/latest',
  );
});

test('the release that is running is not shown', async () => {
  await showsNothing(await startWith(latest(VERSION, OWN)), VERSION);
});

test('another program with the same version is shown', async () => {
  await startWith(latest(VERSION, OTHER));
  await app!.see(newerRelease(VERSION));
});

test('an older release is not shown', async () => {
  await showsNothing(await startWith(latest('0.0.9', OTHER)), '0.0.9');
});

test('a program that was changed when it was installed counts as the one before', async () => {
  const variables = { BARCHASB_CHECKSUM: OTHER };
  await showsNothing(await startWith(latest(VERSION, OTHER), { variables }), VERSION);
});

test('a release without the file, or with a broken one, shows nothing', async () => {
  await showsNothing(await startWith(latest(NEWER, OTHER), { status: 404 }), NEWER);
  await app!.close();
  server!.close();
  await showsNothing(await startWith('<html>'), NEWER);
});

test('nothing is asked if the address is empty', async () => {
  const asked = await startWith(latest(NEWER, OTHER), { variables: { BARCHASB_LATEST: '' } });
  await sleep(500);
  expect(asked).toEqual([]);
  expect(await shown(NEWER)).toBe(0);
});
