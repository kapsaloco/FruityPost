import { bindFruityCopy } from '@kapsaloco/fruityui';
import { element } from './dom';
import type { HttpResponse } from './types';

const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });
const bytes = new Intl.NumberFormat();
const prettyLimit = 12 * 1024 * 1024;

function prettyBody(raw: string): { text: string; note: string } {
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return { text: raw, note: 'This body is shown as raw text.' };
  }

  // Skip string contents while estimating how large the indented output can become.
  let inString = false;
  let depth = 0;
  let size = raw.length;
  for (let index = 0; index < raw.length; index += 1) {
    const token = raw[index];
    if (token === '"') {
      inString = !inString;
      continue;
    }
    if (inString) {
      if (token === '\\') index += 1;
      continue;
    }
    if (token === '{' || token === '[') depth += 1;
    else if (token === '}' || token === ']') depth -= 1;
    else if (token !== ',' && token !== ':') continue;
    size += depth * 2 + 3;
    if (size > prettyLimit) {
      return { text: raw, note: 'Formatted JSON would be too large. Showing raw text.' };
    }
  }
  try {
    return { text: JSON.stringify(value, null, 2), note: '' };
  } catch {
    return { text: raw, note: 'This JSON is nested too deeply to format. Showing raw text.' };
  }
}

function statusStyle(status: number): string {
  if (status >= 500) return ' fr-status--error';
  if (status >= 400) return ' fr-status--warning';
  if (status >= 200 && status < 300) return ' fr-status--success';
  return '';
}

function formatSize(capturedBytes: number): string {
  if (capturedBytes < 1024) return `${bytes.format(capturedBytes)} B`;
  if (capturedBytes < 1024 ** 2) return `${number.format(capturedBytes / 1024)} KiB`;
  return `${number.format(capturedBytes / 1024 ** 2)} MiB`;
}

export function mountResponseViewer(writeText: (value: string) => Promise<void>, announce: (message: string) => void) {
  const inspector = element('#response-inspector');
  const empty = element('#response-empty');
  const loading = element('#response-loading');
  const error = element('#response-error');
  const views = element('#response-views');
  const summary = element('#response-summary');
  const status = element('#response-status');
  const time = element('#response-time');
  const size = element('#response-size');
  const truncated = element('#truncated-notice');
  const pretty = element('#pretty-content');
  const raw = element('#raw-content');
  const responseHeaders = element('#response-headers');
  const prettyNote = element('#pretty-note');
  const rawNote = element('#raw-note');
  const headersNote = element('#headers-note');
  const copy = element<HTMLButtonElement>('#copy-response');
  const viewTabs = element('#response-view-tabs');
  const formatTabs = element('#response-format-tabs');
  const prettyFormat = element<HTMLInputElement>('#pretty-tab');
  const prettyPanel = element('#pretty-panel');
  const rawPanel = element('#raw-panel');
  let copyValues: Record<string, string> = {};
  let unbindCopy: (() => void) | undefined;

  function syncView() {
    const showingBody = element('#response-body-tab', viewTabs).getAttribute('aria-selected') === 'true';
    formatTabs.hidden = views.hidden || !showingBody;
    prettyPanel.hidden = !prettyFormat.checked;
    rawPanel.hidden = prettyFormat.checked;

    unbindCopy?.();
    unbindCopy = undefined;
    copy.removeAttribute('aria-busy');
    const bodyView = prettyFormat.checked ? 'pretty-tab' : 'raw-tab';
    const value = copyValues[showingBody ? bodyView : 'response-headers-tab'];
    copy.disabled = !value;
    if (value) unbindCopy = bindFruityCopy(copy, () => value, writeText, announce);
  }

  const selectedView = new MutationObserver(syncView);
  const selection = { attributes: true, attributeFilter: ['aria-selected'], subtree: true };
  selectedView.observe(viewTabs, selection);
  formatTabs.addEventListener('change', syncView);

  function setState(state: 'empty' | 'loading' | 'error' | 'result') {
    empty.hidden = state !== 'empty';
    loading.hidden = state !== 'loading';
    error.hidden = state !== 'error';
    views.hidden = summary.hidden = state !== 'result';
    inspector.setAttribute('aria-busy', String(state === 'loading'));
    if (state !== 'result') {
      copyValues = {};
      pretty.textContent = raw.textContent = '';
      responseHeaders.replaceChildren();
    }
    syncView();
  }

  function showNote(note: HTMLElement, message: string) {
    note.textContent = message;
    note.hidden = !message;
  }

  function show(response: HttpResponse) {
    const statusText = [response.status, response.reason].filter(Boolean).join(' ');
    status.textContent = statusText;
    status.className = 'fr-status' + statusStyle(response.status);
    time.textContent = `${bytes.format(response.elapsedMs)} ms`;
    const captured = `${bytes.format(response.capturedBytes)} B`;
    size.textContent = formatSize(response.capturedBytes);
    size.title = `${captured} captured${response.truncated ? ' (truncated)' : ''}`;
    truncated.hidden = !response.truncated;

    const body = response.bodyKind === 'text' ? response.bodyText ?? '' : '';
    const noBodyNote = response.bodyKind === 'binary'
      ? 'This response contains binary data or uses an unsupported text encoding.'
      : 'This response has no body.';
    const formatted = !body
      ? { text: '', note: noBodyNote }
      : response.truncated
        ? { text: body, note: 'Showing the captured text.' }
        : prettyBody(body);
    pretty.textContent = formatted.text;
    raw.textContent = body;
    pretty.hidden = !formatted.text;
    raw.hidden = !body;
    pretty.scrollTop = raw.scrollTop = 0;
    showNote(prettyNote, formatted.note);
    showNote(rawNote, body ? '' : noBodyNote);

    const rows = document.createDocumentFragment();
    for (const header of response.headers) {
      const row = document.createElement('div');
      const name = document.createElement('dt');
      const value = document.createElement('dd');
      name.textContent = header.name;
      value.textContent = header.value;
      row.append(name, value);
      rows.append(row);
    }
    responseHeaders.replaceChildren(rows);
    responseHeaders.scrollTop = 0;
    responseHeaders.hidden = !response.headers.length;
    headersNote.hidden = Boolean(response.headers.length);

    copyValues = {
      'pretty-tab': formatted.text,
      'raw-tab': body,
      'response-headers-tab': response.headers.map(({ name, value }) => `${name}: ${value}`).join('\n'),
    };
    setState('result');
    return `HTTP ${statusText}, ${time.textContent}, ${captured} captured${response.truncated ? ', truncated' : ''}.`;
  }

  return {
    show,
    start: () => setState('loading'),
    fail(message: string) {
      error.textContent = message;
      setState('error');
    },
    reset() {
      prettyFormat.checked = true;
      element<HTMLButtonElement>('#response-body-tab').click();
      setState('empty');
    },
    dispose() {
      selectedView.disconnect();
      formatTabs.removeEventListener('change', syncView);
      unbindCopy?.();
    },
  };
}
