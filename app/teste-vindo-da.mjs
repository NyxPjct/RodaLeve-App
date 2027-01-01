// Quem tem uma versão antiga, com outro nome e com o Modo Monstro, instala o SmoothVoicer: o que ela mudou no Windows
// tem que voltar, e só pode sobrar um programa, com a mesma voz e os atalhos no lugar.
//
//   node teste-vindo-da.mjs <instalador velho> <versão velha> <instalador novo> <versão nova>
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  check, click, close, data, installed, onStage, open, powerPlan, program, run, running, say, shell, startup, text,
  uninstall, until,
} from "./teste-apoio.mjs";

const [oldInstaller, oldVersion, newInstaller, newVersion] = process.argv.slice(2);
/** Até a 0.6.0, RodaLeve. Na 0.7.0, Smoth RunVoice. */
const oldName = oldVersion < "0.7" ? "RodaLeve" : "Smoth RunVoice";
const oldProgram = join(process.env.LOCALAPPDATA, oldName, `${oldName.replace(" ", "")}.exe`);
const BALANCED = "381b4222-f694-41f0-9685-ff5bb260df2e";
const records = join(data, "jogos");
const record = join(records, "modo-monstro.json");
const leftover = join(data, "antigo.exe");

const pinned = "$env:APPDATA\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar";
/** Os atalhos do programa e para onde cada um vai. */
const shortcuts = () =>
  shell(`
    $open = New-Object -ComObject WScript.Shell
    $folders = "$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs", [Environment]::GetFolderPath('Desktop'), "${pinned}"
    Get-ChildItem $folders -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
      $to = $open.CreateShortcut($_.FullName).TargetPath
      if ($to -match 'RodaLeve|SmothRunVoice|SmoothVoicer') { "$($_.Directory.Name)/$($_.BaseName) > $(Split-Path $to -Leaf)" }
    }`)
    .split(/\r?\n/)
    .filter(Boolean)
    .sort();
/** O que a lista de programas instalados do Windows mostra. */
const listed = () =>
  shell(`@(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*' |
    Where-Object DisplayName -Match 'RodaLeve|Smoth|Smooth').DisplayName -join ', '`);
/** Tudo o que o Modo Monstro podia mudar no Windows. */
const windows = () => {
  const keys = [
    "Software\\Microsoft\\DirectX\\UserGpuPreferences",
    "Software\\Microsoft\\GameBar",
    "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR",
    "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
    "System\\GameConfigStore",
  ];
  const values = shell(`
    foreach ($key in ${keys.map((key) => `'${key}'`).join(", ")}) {
      $open = Get-Item "HKCU:\\$key" -ErrorAction SilentlyContinue
      if ($open) { $open.GetValueNames() | Sort-Object | ForEach-Object { "$key $_ = $($open.GetValue($_))" } }
    }`);
  return `${powerPlan()}\n${values}`;
};
const changes = (before, after) => {
  const [a, b] = [before, after].map((all) => all.split(/\r?\n/));
  return [...b.filter((one) => !a.includes(one)), ...a.filter((one) => !b.includes(one)).map((one) => `falta ${one}`)];
};

await run(async () => {
  shell(`powercfg /setactive ${BALANCED}`);
  execFileSync(oldInstaller, ["/S"]);
  check(installed(oldProgram) === oldVersion, `a ${oldVersion} publicada instalou`);
  shell(`New-Item -ItemType Directory -Force "${pinned}" | Out-Null
    Copy-Item "$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs\\${oldName}.lnk" "${pinned}"`);
  check(shortcuts().length === 3, `os atalhos do velho: ${shortcuts().join("; ")}`);
  if (oldName !== "RodaLeve") {
    mkdirSync(records, { recursive: true });
    writeFileSync(join(records, "voz.json"), JSON.stringify({ kind: "monster", tone: 2 }));
  }
  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open(oldProgram);
  await sleep(20_000);
  await close();

  const before = windows();
  open(oldProgram);
  await until("o botão do Modo Monstro responder", 60, () => click("Ligar Modo Monstro"));
  await until("o Modo Monstro ligar", 60, async () => (await text()).includes("Voltar tudo ao que era"));
  const mess = changes(before, windows());
  check(mess.length > 0, `o Modo Monstro mudou o Windows: ${mess.join("; ")}`);

  if (oldVersion === "0.5.0") {
    // O programa velho não consegue desfazer na hora, como com um jogo aberto. O novo tem que tentar de novo.
    await close();
    const saved = readFileSync(record);
    writeFileSync(record, "{");
    execFileSync(newInstaller, ["/S"]);
    check(installed() === newVersion, `a ${newVersion} instalou por cima`);
    check(existsSync(leftover), "o que o velho não conseguiu desfazer ficou para depois");
    writeFileSync(record, saved);
    open();
    await until("o novo terminar de desfazer", 60, () => !existsSync(leftover));
  } else {
    // Do mesmo jeito que o velho chama o instalador, e com ele ainda aberto.
    execFileSync(newInstaller, ["/P", "/UPDATE", "/NS", "/R"]);
    check(installed() === newVersion, `a ${newVersion} instalou`);
    check(!existsSync(leftover), "e o velho desfez tudo na hora");
  }
  const left = changes(before, windows());
  check(left.length === 0, `o Windows voltou ao que era${left.length ? `, menos: ${left.join("; ")}` : ""}`);
  await until("ele abrir", 60, () => running().length === 1);
  // Quem já usava o modificador de voz continua em português. Para os outros, vale a língua do Windows: aqui, inglês.
  const word = oldName === "RodaLeve" ? "Version" : "Versão";
  await until("a janela mostrar a versão", 60, async () => (await text()).includes(`${word} ${newVersion}`));
  if (oldName !== "RodaLeve") check((await onStage()) === "Monstro", "a voz escolhida e o português continuam");

  check(!existsSync(records), "sem as anotações do velho");
  check(!existsSync(dirname(oldProgram)), "o programa velho saiu do PC");
  check(!startup("RodaLeve") && !startup("Smoth RunVoice"), "e não abre mais com o Windows");
  check(listed() === "SmoothVoicer", `a lista de programas mostra só o novo: ${listed()}`);
  const after = shortcuts();
  check(
    after.length === 3 && after.every((one) => one.endsWith("> SmoothVoicer.exe")),
    `os atalhos abrem o novo: ${after.join("; ")}`,
  );

  await uninstall();
  // O programa some antes: o desinstalador ainda está limpando o resto.
  await until("a lista de programas e a inicialização ficarem sem ele", 30, () => !listed() && !startup());
  say(`ok: quem vem da ${oldVersion} fica só com o SmoothVoicer`);
});
