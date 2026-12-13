import { invoke, isTauri } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { openUrl } from '@tauri-apps/plugin-opener';
import { initFruity, showFruityToast } from '@kapsaloco/fruityui';
import { FRUITY_UI_VERSION } from '@kapsaloco/fruityui/version';
import fruityIcon from './assets/Glossy Aqua Code Send Icon.png';
import { element } from './dom';
import { mountRequestEditor } from './request';
import { mountResponseViewer } from './response';
import { mountTestRequests } from './test-requests';
import type { HttpResponse, RequestError } from './types';
import { version as appVersion } from '../package.json';

const repository = 'https://github.com/kapsaloco/FruityPost';
const desktop = isTauri();
const form = element<HTMLFormElement>('#request-form');
const status = element('#workspace-status');
const toasts = element('#workspace-toasts');
const announce = (message: string) => { status.textContent = message; };
const toast = (message: string) => showFruityToast(toasts, message);
const disposeFruity = initFruity();
const requestEditor = mountRequestEditor(form);
const responseViewer = mountResponseViewer(
  (value) => desktop ? writeText(value) : navigator.clipboard.writeText(value),
  (message) => { if (message !== 'Copied to clipboard.') toast(message); },
);
let sending = false;
const testApis = mountTestRequests(({ request, title }) => {
  if (sending) return;
  requestEditor.load(request);
  responseViewer.reset();
  element<HTMLInputElement>('#request-url').focus();
  announce(`${title} loaded. Press Send to run it.`);
});

document.querySelectorAll<HTMLImageElement>('[data-fruity-icon]').forEach((icon) => { icon.src = fruityIcon; });
document.querySelectorAll('[data-fruity-ui-version]').forEach((label) => { label.textContent = FRUITY_UI_VERSION; });
if (/Macintosh|Mac OS X/.test(navigator.userAgent)) {
  document.querySelectorAll('[data-send-shortcut]').forEach((label) => { label.textContent = '⌘ + Enter'; });
}
const version = element('#app-version');
version.textContent = appVersion;
if (desktop) {
  void getVersion().then((value) => { version.textContent = value; }).catch(() => undefined);
}

if (desktop && /Windows/.test(navigator.userAgent)) {
  const currentWindow = getCurrentWindow();
  element('#window-chrome').hidden = false;
  element('#window-minimize').addEventListener('click', () => {
    void currentWindow.minimize().catch(() => toast('Could not minimize the window.'));
  });
  element('#window-maximize').addEventListener('click', () => {
    void currentWindow.toggleMaximize().catch(() => toast('Could not resize the window.'));
  });
  element('#window-close').addEventListener('click', () => {
    void currentWindow.close().catch(() => toast('Could not close the window.'));
  });
}

element('#open-repository').addEventListener('click', () => {
  if (desktop) {
    void openUrl(repository).catch(() => toast('Could not open the project repository.'));
  } else {
    window.open(repository, '_blank', 'noopener,noreferrer');
  }
});

function requestError(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'kind' in error && 'message' in error) {
    const { kind, message } = error as RequestError;
    if (['validation', 'timeout', 'network', 'tls', 'response'].includes(kind) && typeof message === 'string') {
      return message;
    }
  }
  return 'FruityPost could not complete the request.';
}

async function send() {
  if (sending) return;
  const input = requestEditor.read();
  if ('error' in input) {
    responseViewer.fail(input.error);
    announce(input.error);
    return;
  }
  if (!desktop) {
    const message = 'Open FruityPost in its desktop window to send requests.';
    responseViewer.fail(message);
    announce(message);
    return;
  }

  const previousFocus = document.activeElement;
  sending = true;
  testApis.disabled = true;
  requestEditor.setBusy(true);
  responseViewer.start();
  announce('Sending request.');
  try {
    const response = await invoke<HttpResponse>('send_request', { request: input.request });
    announce(responseViewer.show(response));
  } catch (error) {
    const message = requestError(error);
    responseViewer.fail(message);
    announce(message);
  } finally {
    sending = false;
    testApis.disabled = false;
    requestEditor.setBusy(false);
    if (previousFocus instanceof HTMLElement && form.contains(previousFocus) && document.activeElement === document.body) {
      previousFocus.focus();
    }
  }
}

form.addEventListener('submit', (event) => {
  event.preventDefault();
  void send();
});
element('#clear-request').addEventListener('click', () => {
  if (sending) return;
  requestEditor.reset();
  responseViewer.reset();
  announce('Request and response cleared.');
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !document.querySelector('dialog[open]') && !event.isComposing) {
    event.preventDefault();
    if (!event.repeat) void send();
  }
});

document.documentElement.removeAttribute('data-starting');

if (import.meta.hot) {
  import.meta.hot.dispose(() => {
    disposeFruity();
    requestEditor.dispose();
    responseViewer.dispose();
  });
}
