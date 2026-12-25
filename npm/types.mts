import { program, render, type RenderError } from "./postyframes/index.js";

const file: string = program();
const { output, text } = await render("film.html", { output: "film.mp4", args: ["--draft"], signal: new AbortController().signal, env: { PF_CORES: "2" } });
const all: string[] = [file, output, text];
const code = (error: RenderError): number | null => error.exitCode;
type Needed = Parameters<typeof render>[1] extends { output: string } ? true : false;
const needed: Needed = true;
export { all, code, needed };
