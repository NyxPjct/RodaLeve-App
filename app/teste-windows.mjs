// Usa o SmoothVoicer como uma pessoa usaria, em um Windows de verdade: instala uma versão velha, clica em
// "Atualizar agora", confere se a nova abriu sozinha com a mesma voz e a mesma língua e desinstala.
// O Windows do GitHub é em inglês, então o programa abre em inglês.
//
//   node teste-windows.mjs <instalador velho> <instalador novo> <versão nova>
//
// O instalador velho precisa ter sido montado com GITHUB_API_URL e GITHUB_SERVER_URL iguais a SITE.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  check, click, close, data, inWindow, installed, onStage, open, pick, run, running, say, shell, text, uninstall, until,
} from "./teste-apoio.mjs";

const [oldInstaller, newInstaller, newVersion] = process.argv.slice(2);
const PORT = 8971;
const SITE = `http://127.0.0.1:${PORT}`;
const REPO = process.env.GITHUB_REPOSITORY;
const settings = () => JSON.parse(readFileSync(join(data, "voz.json"), "utf8"));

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
        $window = (Get-Process SmoothVoicer -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle
        if ($window) { $most = [Math]::Max($most, [Look]::White($window)) }
        Start-Sleep -Milliseconds 300
      }
      $most`),
  );

const installer = readFileSync(newInstaller);
/** O repositório mudou de nome depois da versão velha, e o GitHub leva do nome antigo para o novo. */
const RENAMED = `${REPO}-novo`;
const server = createServer((request, response) => {
  if (request.url === `/repos/${REPO}/releases/latest`) {
    response.writeHead(301, { location: `${SITE}/repositories/1/releases/latest` }).end();
  } else if (request.url === "/repositories/1/releases/latest") {
    response.end(
      JSON.stringify({
        tag_name: `v${newVersion}`,
        html_url: `${SITE}/${RENAMED}/releases/tag/v${newVersion}`,
        body: "- Teste\n\n### English\n\n- Only in English",
        assets: [
          {
            name: "SmoothVoicer-Setup.exe",
            browser_download_url: `${SITE}/${RENAMED}/releases/download/v${newVersion}/SmoothVoicer-Setup.exe`,
            digest: `sha256:${createHash("sha256").update(installer).digest("hex")}`,
          },
        ],
      }),
    );
  } else if (request.url.endsWith("/SmoothVoicer-Setup.exe")) {
    response.setHeader("content-length", installer.length);
    response.end(installer);
  } else {
    response.statusCode = 404;
    response.end();
  }
}).listen(PORT, "127.0.0.1");

await run(async () => {
  execFileSync(oldInstaller, ["/S"]);
  const before = installed();
  check(before !== newVersion, `a versão velha instalou (${before})`);

  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open();
  const white = whitest();
  check(white >= 0 && white < 20, `a primeira abertura não fica em branco (no máximo ${white}%)`);
  await close();
  open();
  const start = Date.now();
  await until("a janela mostrar a versão nova", 60, async () => (await text()).includes(`Version ${newVersion} is ready`));
  say(`ok: a janela abriu e avisou da versão ${newVersion} em ${Math.round((Date.now() - start) / 1000)} s`);
  const old = running();
  check(old.length === 1, "um SmoothVoicer aberto");

  const notes = () => inWindow(`document.querySelector("details p").textContent`);
  check((await notes()) === "- Only in English", "em um Windows em inglês, ele abre em inglês, com as novidades em inglês");
  await until("o botão da língua responder", 30, () => click("Português"));
  await until("a tela ficar em português", 10, async () => (await text()).includes(`Versão ${newVersion} pronta`));
  check((await notes()) === "- Teste", "as novidades também trocam de língua");
  check(settings().language === "pt", "a língua escolhida fica guardada");

  await until("o cartaz responder", 30, () => pick("Monstro"));
  await until("a voz ir para o palco", 10, async () => (await onStage()) === "Monstro");
  check(settings().voice === "monster", "a voz escolhida fica guardada");
  await until("o botão responder", 30, () => click("Atualizar agora"));

  await until("a versão nova ficar no lugar da velha", 120, () => installed() === newVersion);
  const reopened = await until("o SmoothVoicer abrir de novo", 60, () => running().find((id) => !old.includes(id)));
  say(`ok: atualizou para ${newVersion} e abriu de novo sozinho`);
  await sleep(5000);
  check(running().includes(reopened), "ele continua aberto depois de atualizar");

  await until("a versão nova mostrar o número dela", 60, async () => (await text()).includes(`Versão ${newVersion}`));
  check((await onStage()) === "Monstro", "a voz escolhida e a língua continuam as mesmas");
  // Aqui é o GitHub de verdade.
  await until("procurar de novo", 60, () => click("Procurar atualização"));
  const answer = await until("o GitHub responder", 60, async () =>
    (await text()).match(/Você já está na versão mais nova\.|Versão \S+ pronta|Não consegui procurar.*/)?.[0],
  );
  check(!answer.startsWith("Não"), `o GitHub de verdade respondeu: ${answer}`);
  await until("voltar para o inglês", 30, () => click("English"));
  await until("a tela ficar em inglês", 10, async () => (await onStage()) === "Monster");
  say("ok: e volta para o inglês");
  await uninstall();
});
server.close();
server.closeAllConnections();
