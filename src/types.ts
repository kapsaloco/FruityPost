export type HttpMethod = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD' | 'OPTIONS';

export type Row = { enabled: boolean; key: string; value: string };

export type Auth =
  | { kind: 'none' }
  | { kind: 'bearer'; token: string }
  | { kind: 'basic'; username: string; password: string };

export type RequestBody = { kind: 'none' } | { kind: 'json' | 'text'; value: string };

export interface HttpRequest {
  method: HttpMethod;
  url: string;
  params: Row[];
  headers: Row[];
  auth: Auth;
  body: RequestBody;
}

export interface HttpResponse {
  status: number;
  reason: string | null;
  headers: { name: string; value: string }[];
  elapsedMs: number;
  capturedBytes: number;
  truncated: boolean;
  bodyText: string | null;
  bodyKind: 'text' | 'binary';
}

export interface RequestError {
  kind: 'validation' | 'timeout' | 'network' | 'tls' | 'response';
  message: string;
}
