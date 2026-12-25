export interface RenderOptions {
  output: string;
  args?: string[];
  cwd?: string;
  env?: Record<string, string | undefined>;
  signal?: AbortSignal;
}

export interface Rendered {
  output: string;
  text: string;
}

export interface RenderError extends Error {
  exitCode: number | null;
  signal: string | null;
  text: string;
}

export function render(file: string, options: RenderOptions): Promise<Rendered>;
export function program(): string;
