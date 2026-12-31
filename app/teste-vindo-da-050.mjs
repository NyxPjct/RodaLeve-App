// Quem já tinha a 0.5.0 com o Modo Monstro ligado instala a versão nova: o que forçava o PC tem que voltar
// sozinho, e o resto continua. Depois, confere se o exame lê os erros do Windows e se o relatório sai.
//
//   node teste-vindo-da-050.mjs <instalador da 0.5.0> <instalador novo> <versão nova>
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import {
  check, click, close, inWindow, installed, oldProgram, open, powerPlan, program, readExam, run, say, shell, startsWithWindows, text,
  turnOn, uninstall, until,
} from "./teste-apoio.mjs";

const [oldInstaller, newInstaller, newVersion] = process.argv.slice(2);
const BALANCED = "381b4222-f694-41f0-9685-ff5bb260df2e";
const HIGH = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const windowed = () =>
  shell(
    `(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences' -ErrorAction SilentlyContinue).DirectXUserGlobalSettings`,
  );

await run(async () => {
  shell(`powercfg /setactive ${BALANCED}`);
  check(powerPlan() === BALANCED, "começa no plano equilibrado");
  const before = windowed();

  execFileSync(oldInstaller, ["/S"]);
  check(installed(oldProgram) === "0.5.0", "a 0.5.0 publicada instalou");
  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open(oldProgram);
  await sleep(20_000);
  await close();
  open(oldProgram);
  await turnOn();
  check(powerPlan() === HIGH, "a 0.5.0 deixou a energia no máximo");
  check(windowed().includes("SwapEffectUpgradeEnable=1"), "e mudou os jogos em janela");
  await close();

  execFileSync(newInstaller, ["/S"]);
  check(installed() === newVersion, `a ${newVersion} instalou por cima`);
  // Erros como o Windows anota, para o exame achar.
  shell(`
    if (![Diagnostics.EventLog]::SourceExists('Display')) { New-EventLog -LogName System -Source Display }
    Write-EventLog -LogName System -Source Display -EventId 4101 -EntryType Warning -Message 'amdkmdag'
    Write-EventLog -LogName Application -Source 'Application Error' -EventId 1000 -EntryType Error -Message 'JogoDeTeste.exe'
    Write-EventLog -LogName Application -Source 'Application Hang' -EventId 1002 -EntryType Error -Message 'OutroJogo.exe'`);
  open();
  await until("o plano de energia voltar sozinho", 60, () => powerPlan() === BALANCED);
  say("ok: abrir a versão nova devolveu o plano de energia");
  check(windowed() === before, `e os jogos em janela (${windowed() || "vazio, como antes"})`);
  await until("a janela abrir", 60, async () => (await text()).includes(`Versão ${newVersion}`));
  check((await text()).includes("Voltar tudo ao que era"), "o resto do Modo Monstro continua ligado");
  check(startsWithWindows().includes("--vigia"), "e o vigia abre com o Windows");
  check(!(await text()).includes("Energia no máximo"), "a energia no máximo não é mais oferecida");

  const exam = await readExam();
  check(/a placa de vídeo parou de responder 1 vez/.test(exam), "o exame achou a placa que parou de responder");
  check(/JogoDeTeste\.exe fechou com erro 1 vez/.test(exam), "e o jogo que fechou");
  check(/OutroJogo\.exe parou de responder 1 vez/.test(exam), "e o que travou");
  check((await text()).includes("O Windows anotou erros sérios neste PC"), "e avisou no alto da tela");

  await until("o botão do relatório responder", 30, () => click("Copiar relatório"));
  const answer = await until("o relatório sair", 30, async () =>
    (await text()).match(/Relatório copiado|O Windows não deixou copiar/)?.[0],
  );
  const report =
    answer === "Relatório copiado"
      ? shell("[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw")
      : await inWindow(`document.querySelector("textarea").value`);
  console.log(report);
  check(
    report.startsWith(`Smoth RunVoice ${newVersion}`) && report.includes("JogoDeTeste.exe"),
    `o relatório saiu (${answer})`,
  );
  check(!report.includes(process.env.USERNAME), "sem o nome da pessoa");

  execFileSync(program, ["--desfaz"]);
  check(!startsWithWindows(), "desfazer tirou o Smoth RunVoice da inicialização");
  await uninstall();
});
