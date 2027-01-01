// O que os testes no Windows de verdade usam para mexer no programa como uma pessoa.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, openSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const DEBUG = 9333;
const local = process.env.LOCALAPPDATA;
const spoken = join(process.env.TEMP, "smoothvoicer-fala.txt");
export const program = join(local, "SmoothVoicer", "SmoothVoicer.exe");
export const data = join(local, "io.github.rodaleve");

// Os avisos aparecem na página da conferência, sem precisar abrir o diário.
export const say = (text) => console.log(`::notice::${text}`);
export const shell = (command) =>
  execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
export const installed = (path = program) => shell(`(Get-Item '${path}').VersionInfo.ProductVersion`);
/** Os SmoothVoicer abertos, sem contar o segundo programa, que só devolve o microfone. */
export const running = () =>
  shell(
    `@(Get-CimInstance Win32_Process -Filter "Name='SmoothVoicer.exe'" | Where-Object CommandLine -NotMatch '--devolve').ProcessId -join ' '`,
  )
    .split(" ")
    .filter(Boolean);
/** O que abre com o Windows, com este nome. */
export const startup = (name = "SmoothVoicer") =>
  shell(`(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run').'${name}'`);
export const powerPlan = () => shell("powercfg /getactivescheme").match(/[0-9a-f-]{36}/i)?.[0];

export function check(ok, text) {
  if (!ok) throw new Error(text);
  say(`ok: ${text}`);
}

export async function until(what, seconds, action) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try {
      const found = await action();
      if (found) return found;
    } catch (error) {
      if (String(error) !== String(last)) console.log(`${new Date().toISOString().slice(11, 19)} ${what}: ${error} ${error.cause ?? ""}`);
      last = error;
    }
    await sleep(500);
  }
  throw new Error(`Não aconteceu em ${seconds} s: ${what}. ${last ?? ""}`);
}

export function open(path = program) {
  const file = openSync(spoken, "a");
  spawn(path, [], { detached: true, stdio: ["ignore", file, file] }).unref();
}

/** Fecha o que estiver aberto. Não haver nada para fechar não é um erro. */
export async function close() {
  shell("Stop-Process -Name SmoothVoicer, SmothRunVoice, RodaLeve, msedgewebview2 -Force -ErrorAction SilentlyContinue; exit 0");
  await sleep(3000);
}

/** Roda `script` dentro da janela do programa, como se a pessoa tivesse clicado. */
export async function inWindow(script) {
  const pages = await (await fetch(`http://127.0.0.1:${DEBUG}/json`)).json();
  const page = pages.find((one) => one.type === "page");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  try {
    await new Promise((resolve, reject) => {
      socket.onopen = resolve;
      socket.onerror = () => reject(new Error("a janela não respondeu"));
    });
    const answer = new Promise((resolve) => (socket.onmessage = (event) => resolve(JSON.parse(event.data))));
    const params = { expression: script, returnByValue: true, userGesture: true };
    socket.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params }));
    const { result } = await answer;
    if (result?.result?.value === undefined) {
      throw new Error(`${page.url} respondeu ${JSON.stringify(result).slice(0, 500)}`);
    }
    return result.result.value;
  } finally {
    socket.close();
  }
}
export const text = () => inWindow("document.body.innerText");
export const click = (name) =>
  inWindow(`(() => {
    const button = [...document.querySelectorAll("button")].find((b) => b.innerText.trim() === ${JSON.stringify(name)});
    if (!button || button.disabled) return false;
    button.click();
    return true;
  })()`);

/** O nome da voz que está no palco. */
export const onStage = () => inWindow(`document.querySelector("section h2")?.innerText ?? ""`);
/** Escolhe uma voz pelo cartaz dela. */
export const pick = (name) =>
  inWindow(`(() => {
    const poster = [...document.querySelectorAll("li button")].find((b) => b.querySelector(".name").innerText === ${JSON.stringify(name)});
    poster?.click();
    return poster !== undefined;
  })()`);

/** Desinstala e espera o programa sair do PC. */
export async function uninstall() {
  await close();
  execFileSync(join(local, "SmoothVoicer", "uninstall.exe"), ["/S"]);
  // O desinstalador continua em uma cópia dele mesmo.
  await until("o programa sair do PC", 60, () => !existsSync(program));
  say("ok: desinstalou");
}

/** Roda o teste com a janela aberta para ele. Se falhar, mostra o que o programa deixou escrito. */
export async function run(test) {
  // Como administrador, que é o caso no GitHub, o WebView2 só aceita a porta de teste por aqui.
  const policy = "HKLM:\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
  shell(`New-Item '${policy}' -Force | Out-Null;
    foreach ($name in 'SmoothVoicer.exe', 'SmothRunVoice.exe', 'RodaLeve.exe') {
      Set-ItemProperty '${policy}' $name '--remote-debugging-port=${DEBUG}'
    }`);
  try {
    await test();
  } catch (error) {
    const read = (path) => (existsSync(path) ? readFileSync(path, "utf8").slice(-1500) : "(não existe)");
    const seen = shell(
      `Get-CimInstance Win32_Process | Where-Object Name -Match 'SmoothVoicer|SmothRunVoice|RodaLeve|antigo|webview2' | ForEach-Object { $_.CommandLine }`,
    );
    const windows = shell(
      "Get-Process SmoothVoicer -ErrorAction SilentlyContinue | ForEach-Object { $_.MainWindowTitle }; exit 0",
    );
    console.log(`Diário: ${read(join(data, "smoothvoicer.log"))}\nFala: ${read(spoken)}\nJanelas: ${windows}\nAbertos:\n${seen}`);
    console.log(`::error::${String(error.message).replace(/\r?\n/g, "%0A")}`);
    process.exitCode = 1;
  } finally {
    shell(`Remove-Item '${policy}'`);
  }
}
