// Usa o RodaLeve como uma pessoa usaria, em um Windows de verdade: instala uma versão velha, clica em
// "Atualizar agora", confere se a nova abriu sozinha, desfaz tudo e desinstala.
//
//   node teste-windows.mjs <instalador velho> <instalador novo> <versão nova>
//
// O instalador velho precisa ter sido montado com GITHUB_API_URL e GITHUB_SERVER_URL iguais a SITE.
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, openSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [oldInstaller, newInstaller, newVersion] = process.argv.slice(2);
const PORT = 8971;
const SITE = `http://127.0.0.1:${PORT}`;
const DEBUG = 9333;
const REPO = process.env.GITHUB_REPOSITORY;
const local = process.env.LOCALAPPDATA;
const program = join(local, "RodaLeve", "RodaLeve.exe");
const data = join(local, "io.github.rodaleve");
const guard = join(data, "jogos", "vigia.json");

// Os avisos aparecem na página da conferência, sem precisar abrir o diário.
const say = (text) => console.log(`::notice::${text}`);
const shell = (command) =>
  execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
const installed = () => shell(`(Get-Item '${program}').VersionInfo.ProductVersion`);
/** Os RodaLeve abertos, sem contar o segundo programa, que só solta o que ficou seguro. */
const running = () =>
  shell(
    `@(Get-CimInstance Win32_Process -Filter "Name='RodaLeve.exe'" | Where-Object CommandLine -NotMatch '--solta').ProcessId -join ' '`,
  )
    .split(" ")
    .filter(Boolean);
const startsWithWindows = () =>
  shell(`(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run').RodaLeve`);

const powerPlan = () => shell("powercfg /getactivescheme").match(/[0-9a-f-]{36}/i)?.[0];

function check(ok, text) {
  if (!ok) throw new Error(text);
  say(`ok: ${text}`);
}

async function until(what, seconds, action) {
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

const spoken = join(process.env.TEMP, "rodaleve-fala.txt");

function open() {
  const file = openSync(spoken, "a");
  spawn(program, [], { detached: true, stdio: ["ignore", file, file] }).unref();
}

/** Roda `script` dentro da janela do RodaLeve. */
async function inWindow(script) {
  const pages = await (await fetch(`http://127.0.0.1:${DEBUG}/json`)).json();
  const page = pages.find((one) => one.type === "page");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  try {
    await new Promise((resolve, reject) => {
      socket.onopen = resolve;
      socket.onerror = () => reject(new Error("a janela não respondeu"));
    });
    const answer = new Promise((resolve) => (socket.onmessage = (event) => resolve(JSON.parse(event.data))));
    socket.send(
      JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: script, returnByValue: true } }),
    );
    const { result } = await answer;
    if (result?.result?.value === undefined) {
      throw new Error(`${page.url} respondeu ${JSON.stringify(result).slice(0, 500)}`);
    }
    return result.result.value;
  } finally {
    socket.close();
  }
}
const text = () => inWindow("document.body.innerText");
const click = (name) =>
  inWindow(`(() => {
    const button = [...document.querySelectorAll("button")].find((b) => b.innerText.trim() === ${JSON.stringify(name)});
    if (!button || button.disabled) return false;
    button.click();
    return true;
  })()`);

/** Olha a janela por 20 segundos e diz quanto dela chegou a ficar branca, em %. */
const whitest = () =>
  Number(
    shell(`
      Add-Type -ReferencedAssemblies System.Drawing @"
        using System; using System.Drawing; using System.Runtime.InteropServices;
        public class Look {
          [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr target, uint flags);
          [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, int[] rect);
          public static int White(IntPtr window) {
            int[] r = new int[4];
            GetWindowRect(window, r);
            int width = r[2] - r[0], height = r[3] - r[1], white = 0, all = 0;
            if (width < 50 || height < 50) return -1;
            using (var picture = new Bitmap(width, height)) {
              using (var g = Graphics.FromImage(picture)) {
                var target = g.GetHdc();
                PrintWindow(window, target, 2);
                g.ReleaseHdc(target);
              }
              // Sem a barra do título.
              for (int x = 0; x < width; x += 6)
                for (int y = 40; y < height; y += 6) {
                  var c = picture.GetPixel(x, y);
                  all++;
                  if (c.R > 250 && c.G > 250 && c.B > 250) white++;
                }
            }
            return 100 * white / all;
          }
        }
"@
      $most = -1
      $clock = [Diagnostics.Stopwatch]::StartNew()
      while ($clock.Elapsed.TotalSeconds -lt 20) {
        $window = (Get-Process RodaLeve -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle
        if ($window) { $most = [Math]::Max($most, [Look]::White($window)) }
        Start-Sleep -Milliseconds 300
      }
      $most`),
  );

const installer = readFileSync(newInstaller);
const server = createServer((request, response) => {
  if (request.url === `/repos/${REPO}/releases/latest`) {
    response.end(
      JSON.stringify({
        tag_name: `v${newVersion}`,
        body: "- Teste",
        assets: [
          {
            name: "RodaLeve-instalador.exe",
            browser_download_url: `${SITE}/${REPO}/releases/download/v${newVersion}/RodaLeve-instalador.exe`,
            digest: `sha256:${createHash("sha256").update(installer).digest("hex")}`,
          },
        ],
      }),
    );
  } else if (request.url.endsWith("/RodaLeve-instalador.exe")) {
    response.setHeader("content-length", installer.length);
    response.end(installer);
  } else {
    response.statusCode = 404;
    response.end();
  }
}).listen(PORT, "127.0.0.1");

// Como administrador, que é o caso no GitHub, o WebView2 só aceita a porta de teste por aqui.
const policy = "HKLM:\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
shell(`New-Item '${policy}' -Force | Out-Null;
  Set-ItemProperty '${policy}' RodaLeve.exe '--remote-debugging-port=${DEBUG}'`);

try {
  execFileSync(oldInstaller, ["/S"]);
  const before = installed();
  check(before !== newVersion, `a versão velha instalou (${before})`);
  const plan = powerPlan();

  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open();
  const white = whitest();
  check(white >= 0 && white < 20, `a primeira abertura não fica em branco (no máximo ${white}%)`);
  shell("Stop-Process -Name RodaLeve, msedgewebview2 -Force -ErrorAction SilentlyContinue");
  await sleep(3000);
  open();
  const start = Date.now();
  await until("a janela mostrar a versão nova", 60, async () => (await text()).includes(`Versão ${newVersion} pronta`));
  say(`ok: a janela abriu e avisou da versão ${newVersion} em ${Math.round((Date.now() - start) / 1000)} s`);
  const old = running();
  check(old.length === 1, "um RodaLeve aberto");

  await until("o botão do Modo Monstro responder", 60, () => click("Ligar Modo Monstro"));
  await until("o Modo Monstro ligar", 60, async () => (await text()).includes("Voltar tudo ao que era"));
  const refused = await inWindow(
    `[...document.querySelectorAll("[role=alert]")].map((one) => one.innerText).join(" | ")`,
  );
  check(!refused, `o Modo Monstro ligou neste Windows${refused && `, mas: ${refused}`}`);
  check(startsWithWindows().includes("--vigia"), "ele abre com o Windows");
  await until("o botão responder", 30, () => click("Atualizar agora"));

  await until("a versão nova ficar no lugar da velha", 120, () => installed() === newVersion);
  const reopened = await until("o RodaLeve abrir de novo", 60, () => running().find((id) => !old.includes(id)));
  say(`ok: atualizou para ${newVersion} e abriu de novo sozinho`);
  await sleep(5000);
  check(running().includes(reopened), "ele continua aberto depois de atualizar");
  check(JSON.parse(readFileSync(guard, "utf8")).on, "o vigia continua ligado");
  check(startsWithWindows().includes("--vigia"), "ele continua abrindo com o Windows");

  await until("a versão nova mostrar o número dela", 60, async () => (await text()).includes(`Versão ${newVersion}`));
  // Aqui é o GitHub de verdade.
  await until("procurar de novo", 60, () => click("Procurar atualização"));
  const answer = await until("o GitHub responder", 60, async () =>
    (await text()).match(/Você já está na versão mais nova\.|Versão \S+ pronta|Não consegui procurar.*/)?.[0],
  );
  check(!answer.startsWith("Não"), `o GitHub de verdade respondeu: ${answer}`);
  await until("o exame terminar", 90, async () => (await text()).includes("Examinar de novo"));
  const exam = await inWindow(
    `[...document.querySelectorAll(".parts li")].map((li) => li.innerText.replace(/\\s+/g, " ")).join(" | ")`,
  );
  say(`exame deste Windows: ${exam}`);

  execFileSync(program, ["--desfaz"]);
  check(powerPlan() === plan, "desfazer devolveu o plano de energia de antes");
  check(!startsWithWindows(), "e tirou o RodaLeve da inicialização");
  shell("Stop-Process -Name RodaLeve -Force -ErrorAction SilentlyContinue");
  await sleep(2000);
  execFileSync(join(local, "RodaLeve", "uninstall.exe"), ["/S"]);
  // O desinstalador continua em uma cópia dele mesmo.
  await until("o programa sair do PC", 60, () => !existsSync(program));
  say("ok: desinstalou");
} catch (error) {
  const read = (path) => (existsSync(path) ? readFileSync(path, "utf8").slice(-1500) : "(não existe)");
  const seen = shell(
    `Get-CimInstance Win32_Process | Where-Object Name -Match 'RodaLeve|webview2' | ForEach-Object { $_.CommandLine }`,
  );
  const windows = shell("Get-Process RodaLeve -ErrorAction SilentlyContinue | ForEach-Object { $_.MainWindowTitle }");
  console.log(`Diário: ${read(join(data, "rodaleve.log"))}\nFala: ${read(spoken)}\nJanelas: ${windows}\nAbertos:\n${seen}`);
  console.log(`::error::${String(error.message).replace(/\r?\n/g, "%0A")}`);
  process.exitCode = 1;
} finally {
  server.close();
  server.closeAllConnections();
  shell(`Remove-Item '${policy}'`);
}
