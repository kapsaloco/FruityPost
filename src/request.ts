import { enhanceSelect } from '@kapsaloco/fruityui';
import { element } from './dom';
import type { Auth, HttpMethod, HttpRequest, RequestBody, Row } from './types';

function rowEditor(kind: 'parameter' | 'header', rows: HTMLElement, add: HTMLButtonElement) {
  const template = element<HTMLTemplateElement>('#request-row-template');
  const keyName = kind === 'parameter' ? 'Key' : 'Name';

  function updateLabels() {
    Array.from(rows.children).forEach((row, index) => {
      const description = `${kind} ${index + 1}`;
      row.setAttribute('role', 'group');
      row.setAttribute('aria-label', description);
      element('.row-active', row).setAttribute('aria-label', `Enable ${description}`);
      element('.row-key', row).setAttribute('aria-label', `${keyName} for ${description}`);
      element('.row-value', row).setAttribute('aria-label', `Value for ${description}`);
      element('.row-remove', row).setAttribute('aria-label', `Remove ${description}`);
    });
  }

  function append(initial: Row = { enabled: true, key: '', value: '' }, focus = false) {
    const row = template.content.firstElementChild!.cloneNode(true) as HTMLElement;
    const key = element<HTMLInputElement>('.row-key', row);
    const value = element<HTMLInputElement>('.row-value', row);
    key.placeholder = kind === 'parameter' ? 'e.g. page' : 'e.g. Accept';
    value.placeholder = kind === 'parameter' ? 'e.g. 1' : 'e.g. application/json';
    element<HTMLInputElement>('.row-active', row).checked = initial.enabled;
    key.value = initial.key;
    value.value = initial.value;
    element<HTMLButtonElement>('.row-remove', row).addEventListener('click', () => {
      const adjacent = row.nextElementSibling ?? row.previousElementSibling;
      row.remove();
      updateLabels();
      if (adjacent) element<HTMLInputElement>('.row-key', adjacent).focus();
      else add.focus();
    });
    rows.append(row);
    updateLabels();
    if (focus) key.focus();
  }

  function reset(initial: Row[] = []) {
    rows.replaceChildren();
    if (initial.length) initial.forEach((value) => append(value));
    else append();
  }

  add.addEventListener('click', () => append(undefined, true));
  reset();

  return {
    reset,
    read: (): Row[] => Array.from(rows.children, (row) => ({
      enabled: element<HTMLInputElement>('.row-active', row).checked,
      key: element<HTMLInputElement>('.row-key', row).value,
      value: element<HTMLInputElement>('.row-value', row).value,
    })),
  };
}

export function mountRequestEditor(form: HTMLFormElement) {
  const fields = element<HTMLFieldSetElement>('#request-fields');
  const method = element<HTMLSelectElement>('#request-method');
  const syncMethod = enhanceSelect(method);
  const url = element<HTMLInputElement>('#request-url');
  const urlError = element('#url-error');
  const bodyError = element('#body-error');
  const authModes = element<HTMLFieldSetElement>('#auth-kind');
  const authKind = form.elements.namedItem('request-auth') as RadioNodeList;
  const authNone = element('#auth-none');
  const token = element<HTMLInputElement>('#auth-token');
  const username = element<HTMLInputElement>('#auth-username');
  const password = element<HTMLInputElement>('#auth-password');
  const bodyModes = element<HTMLFieldSetElement>('#body-kind');
  const bodyKind = form.elements.namedItem('request-body-format') as RadioNodeList;
  const bodyNone = element('#body-none');
  const bodyValue = element<HTMLTextAreaElement>('#body-value');
  const bodyHelp = element('#body-help');
  const bodyEditor = element('#body-editor');
  const bearerFields = element('#bearer-fields');
  const basicFields = element('#basic-fields');
  const send = element<HTMLButtonElement>('#send-request');
  const sendLabel = element('#send-label');
  const sendSpinner = element('#send-spinner');
  const sendArrow = element('#send-arrow');
  const paramRows = rowEditor('parameter', element('#param-rows'), element('#add-param'));
  const headerRows = rowEditor('header', element('#header-rows'), element('#add-header'));
  const authTab = element('#auth-tab');
  const authTabs = element('#auth-tab').parentElement!;

  function setIssue(input: HTMLElement, notice: HTMLElement, invalid: boolean) {
    if (invalid) input.setAttribute('aria-invalid', 'true');
    else input.removeAttribute('aria-invalid');
    notice.hidden = !invalid;
  }

  function remask() {
    for (const input of [token, password]) {
      if (input.type === 'text') {
        element<HTMLButtonElement>('[data-fr-password-toggle]', input.parentElement!).click();
      }
    }
  }

  function syncAuth() {
    remask();
    authNone.hidden = authKind.value !== 'none';
    bearerFields.hidden = authKind.value !== 'bearer';
    basicFields.hidden = authKind.value !== 'basic';
  }

  function syncBody() {
    const forbidden = method.value === 'GET' || method.value === 'HEAD';
    bodyModes.disabled = forbidden;
    bodyHelp.hidden = !forbidden;
    bodyNone.hidden = forbidden || bodyKind.value !== 'none';
    bodyEditor.hidden = forbidden || bodyKind.value === 'none';
    bodyValue.disabled = bodyEditor.hidden;
    bodyValue.placeholder = bodyKind.value === 'json' ? '{"key": "value"}' : 'Enter a request body';
    setIssue(bodyValue, bodyError, false);
  }

  function readAuth(): Auth {
    switch (authKind.value) {
      case 'bearer': return { kind: 'bearer', token: token.value };
      case 'basic': return { kind: 'basic', username: username.value, password: password.value };
      default: return { kind: 'none' };
    }
  }

  function read(): { request: HttpRequest } | { error: string } {
    const address = url.value.trim();
    if (!address || !/^https?:\/\//i.test(address) || !url.validity.valid) {
      setIssue(url, urlError, true);
      url.focus();
      return { error: urlError.textContent! };
    }

    let body: RequestBody = { kind: 'none' };
    if (!bodyValue.disabled && (bodyKind.value === 'json' || bodyKind.value === 'text')) {
      if (bodyKind.value === 'json') {
        try {
          JSON.parse(bodyValue.value);
        } catch {
          setIssue(bodyValue, bodyError, true);
          element<HTMLButtonElement>('#body-tab').click();
          bodyValue.focus();
          return { error: bodyError.textContent! };
        }
      }
      body = { kind: bodyKind.value, value: bodyValue.value };
    }

    return {
      request: {
        method: method.value as HttpMethod,
        url: address,
        params: paramRows.read(),
        headers: headerRows.read(),
        auth: readAuth(),
        body,
      },
    };
  }

  function setBusy(busy: boolean) {
    if (busy) {
      remask();
      element('#request-method-menu').hidden = true;
      element('#request-method-trigger').setAttribute('aria-expanded', 'false');
    }
    fields.disabled = busy;
    form.setAttribute('aria-busy', String(busy));
    send.setAttribute('aria-busy', String(busy));
    sendSpinner.hidden = !busy;
    sendArrow.hidden = busy;
    sendLabel.textContent = busy ? 'Sending…' : 'Send';
  }

  const authSelection = new MutationObserver(() => {
    if (authTab.getAttribute('aria-selected') !== 'true') remask();
  });
  authSelection.observe(authTabs, { attributes: true, attributeFilter: ['aria-selected'], subtree: true });

  url.addEventListener('input', () => setIssue(url, urlError, false));
  bodyValue.addEventListener('input', () => setIssue(bodyValue, bodyError, false));
  method.addEventListener('change', syncBody);
  bodyModes.addEventListener('change', syncBody);
  authModes.addEventListener('change', syncAuth);
  syncAuth();
  syncBody();

  function setRequest(request?: HttpRequest) {
    remask();
    form.reset();
    paramRows.reset(request?.params);
    headerRows.reset(request?.headers);
    let activeTab = '#params-tab';
    if (request) {
      method.value = request.method;
      url.value = request.url;
      authKind.value = request.auth.kind;
      bodyKind.value = request.body.kind;
      if (request.auth.kind === 'bearer') token.value = request.auth.token;
      if (request.auth.kind === 'basic') {
        username.value = request.auth.username;
        password.value = request.auth.password;
      }
      if (request.body.kind !== 'none') {
        bodyValue.value = request.body.value;
        activeTab = '#body-tab';
      } else if (request.auth.kind !== 'none') {
        activeTab = '#auth-tab';
      } else if (request.headers.length && !request.params.length) {
        activeTab = '#headers-tab';
      }
    }
    syncMethod();
    syncAuth();
    syncBody();
    setIssue(url, urlError, false);
    element<HTMLButtonElement>(activeTab).click();
  }

  return {
    read,
    setBusy,
    load: setRequest,
    reset() {
      setRequest();
      url.focus();
    },
    dispose: () => authSelection.disconnect(),
  };
}
