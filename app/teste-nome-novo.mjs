// Quem tem o RodaLeve 0.6.0 atualiza por dentro dele e fica com o Smoth RunVoice: um programa só, com os mesmos
// ajustes e os atalhos no lugar.
//
//   node teste-nome-novo.mjs <instalador da 0.6.0> <instalador novo> <versão nova>
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  check, close, installed, oldProgram, open, program, run, running, say, shell, startsWithWindows, text, turnOn,
  uninstall, until,
} from "./teste-apoio.mjs";

const [oldInstaller, newInstaller, newVersion] = process.argv.slice(2);
const pinned = "$env:APPDATA\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar";
/** Os atalhos do programa e para onde cada um vai. */
const shortcuts = () =>
  shell(`
    $open = New-Object -ComObject WScript.Shell
    $folders = "$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs", [Environment]::GetFolderPath('Desktop'), "${pinned}"
    Get-ChildItem $folders -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
      $to = $open.CreateShortcut($_.FullName).TargetPath
      if ($to -match 'RodaLeve|SmothRunVoice') { "$($_.Directory.Name)/$($_.BaseName) > $(Split-Path $to -Leaf)" }
    }`)
    .split(/\r?\n/)
    .filter(Boolean)
    .sort();
/** O que a lista de programas instalados do Windows mostra. */
const listed = () =>
  shell(`@(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*' |
    Where-Object DisplayName -Match 'RodaLeve|Smoth').DisplayName -join ', '`);

await run(async () => {
  execFileSync(oldInstaller, ["/S"]);
  check(installed(oldProgram) === "0.6.0", "a 0.6.0 publicada instalou");
  shell(`New-Item -ItemType Directory -Force "${pinned}" | Out-Null
    Copy-Item "$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs\\RodaLeve.lnk" "${pinned}"`);
  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open(oldProgram);
  await sleep(20_000);
  await close();
  open(oldProgram);
  await turnOn();
  const before = shortcuts();
  check(before.length === 3, `os atalhos do velho: ${before.join("; ")}`);

  // Do mesmo jeito que a 0.6.0 chama o instalador, e com ela ainda aberta.
  execFileSync(newInstaller, ["/P", "/UPDATE", "/NS", "/R"]);
  check(installed() === newVersion, `a ${newVersion} instalou`);
  check(startsWithWindows().includes("SmothRunVoice.exe"), "o instalador já deixou o novo abrindo com o Windows");
  await until("ele abrir sozinho", 60, () => running().length === 1);
  await until("a janela mostrar a versão", 60, async () => (await text()).includes(`Versão ${newVersion}`));
  check((await text()).includes("Voltar tudo ao que era"), "o Modo Monstro continua ligado");
  check(!existsSync(dirname(oldProgram)), "o programa velho saiu do PC");
  check(listed() === "Smoth RunVoice", `a lista de programas mostra só ele: ${listed()}`);
  const after = shortcuts();
  check(
    after.length === 3 && after.every((one) => one.endsWith("> SmothRunVoice.exe")),
    `os atalhos abrem o novo: ${after.join("; ")}`,
  );

  execFileSync(program, ["--desfaz"]);
  check(!startsWithWindows(), "desfazer tirou o programa da inicialização");
  await uninstall();
  check(!listed(), "e a lista de programas ficou limpa");
  say("ok: a troca de nome não perdeu nada");
});
