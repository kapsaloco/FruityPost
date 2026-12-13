import { element } from './dom';
import type { HttpRequest } from './types';

type TestRequest = { title: string; expected: string; request: HttpRequest };

function request(url: string, options: Partial<Omit<HttpRequest, 'url'>> = {}): HttpRequest {
  return {
    method: 'GET',
    url,
    params: [],
    headers: [],
    auth: { kind: 'none' },
    body: { kind: 'none' },
    ...options,
  };
}

const examples: TestRequest[] = [
  {
    title: 'Read JSON',
    request: request('https://httpbin.org/json'),
    expected: '200 OK with a sample slideshow. Try Pretty and Raw in the response.',
  },
  {
    title: 'Echo parameters and headers',
    request: request('https://httpbin.org/get', {
      params: [
        { enabled: true, key: 'tag', value: 'one' },
        { enabled: true, key: 'tag', value: 'two' },
      ],
      headers: [{ enabled: true, key: 'X-Fruity-Test', value: 'hello' }],
    }),
    expected: '200 OK. The JSON echoes both tag values and the X-Fruity-Test header.',
  },
  {
    title: 'Send a JSON body',
    request: request('https://httpbin.org/post', {
      method: 'POST',
      body: { kind: 'json', value: '{"hello":"FruityPost"}' },
    }),
    expected: '200 OK. The json field echoes the submitted body.',
  },
  {
    title: 'Inspect a redirect',
    request: request('https://httpbin.org/redirect-to?url=%2Fget'),
    expected: '302 Found. Open the response Headers tab to see Location: /get.',
  },
  {
    title: 'Receive a binary response',
    request: request('https://httpbin.org/bytes/32'),
    expected: '200 OK with 32 captured bytes and a binary-body notice.',
  },
];

function describeSetup({ params, headers, body }: HttpRequest): string {
  const details: string[] = [];
  if (params.length) details.push(`Params: ${params.map(({ key, value }) => `${key} = ${value}`).join(', ')}`);
  if (headers.length) details.push(`Headers: ${headers.map(({ key, value }) => `${key}: ${value}`).join(', ')}`);
  if (body.kind === 'json') details.push(`Raw JSON: ${body.value}`);
  return details.join('\n');
}

export function mountTestRequests(load: (example: TestRequest) => void) {
  const dialog = element<HTMLDialogElement>('#test-apis-dialog');
  const list = element('#test-api-list');
  const template = element<HTMLTemplateElement>('#test-api-template');
  const open = element<HTMLButtonElement>('#open-test-apis');
  const rows = document.createDocumentFragment();

  for (const example of examples) {
    const row = template.content.cloneNode(true) as DocumentFragment;
    const setup = element('[data-test-setup]', row);
    const button = element<HTMLButtonElement>('[data-load-test]', row);
    element('[data-test-method]', row).textContent = example.request.method;
    element('[data-test-title]', row).textContent = example.title;
    element('[data-test-url]', row).textContent = example.request.url;
    element('[data-test-result]', row).textContent = example.expected;
    setup.textContent = describeSetup(example.request);
    setup.hidden = !setup.textContent;
    button.setAttribute('aria-label', `Load request: ${example.title}`);
    button.addEventListener('click', () => {
      dialog.addEventListener('close', () => load(example), { once: true });
      dialog.close();
    });
    rows.append(row);
  }
  list.replaceChildren(rows);
  return open;
}
