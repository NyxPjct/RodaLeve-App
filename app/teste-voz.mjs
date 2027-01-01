// Usa o modificador de voz em um Windows de verdade: instala o microfone virtual pelo programa, fala por um
// microfone de mentira, confere o que um jogo ouviria e se o microfone de verdade volta em todos os casos.
//
//   node teste-voz.mjs <instalador> <programa "som", de crates/core/examples>
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdirSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  check, click, close, inWindow, open, pick, run, running, say, shell, startup, text, uninstall, until,
} from "./teste-apoio.mjs";

const [installer, tool] = process.argv.slice(2).map((path) => resolve(path));
const work = join(process.env.TEMP, "teste-voz");
const VOICE = 110;
/** Outro cabo da VB-Audio, com outro nome: o que toca na entrada dele sai na saída, como se fosse alguém falando. */
const MIC = "Hi-Fi Cable Output (VB-Audio";
const MOUTH = "Hi-Fi Cable Input (VB-Audio";
const VIRTUAL = "CABLE Output (VB-Audio Virtual Cable)";

const som = (...rest) => execFileSync(tool, rest, { encoding: "utf8" }).trim();
/** O nome do aparelho principal, o que os jogos usam. */
const main = (way) => {
  const line = som("lista").split(/\r?\n/).find((one) => one.startsWith(`${way} |`) && one.includes("principal true"));
  return line?.split(" | ")[1] ?? "nenhum";
};
/** O que um programa ouve em um microfone. Sem dizer qual, no virtual, como um jogo. */
function heard(seconds = 5, microphone = VIRTUAL) {
  const answer = som("grava", microphone, String(seconds), join(work, "jogo.f32"));
  const [, volume, tone, gap] = answer.match(/volume ([\d.]+) tom (\d+) buraco ([\d.]+)/) ?? [answer, 0, 0, 0];
  return { answer, volume: Number(volume), tone: Number(tone), gap: Number(gap) };
}

async function get(url, sha256) {
  const response = await fetch(url);
  const body = Buffer.from(await response.arrayBuffer());
  check(createHash("sha256").update(body).digest("hex") === sha256, `${url} é o arquivo esperado`);
  const zip = join(work, url.split("/").pop());
  writeFileSync(zip, body);
  const folder = zip.replace(/\.zip$/, "");
  shell(`Expand-Archive '${zip}' '${folder}' -Force`);
  return folder;
}

async function fakeMicrophone() {
  const site = "https://download.vb-audio.com/Download_CABLE";
  // O driver dele é antigo e não tem a assinatura da Microsoft. O do VB-CABLE velho foi assinado pela mesma pessoa.
  const cable = await get(`${site}/VBCABLE_Driver_Pack46.zip`, "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90");
  const hifi = await get(`${site}/HiFiCableAsioBridgeSetup_v1007.zip`, "3ecf204bfd8579d36bb918f9856eb1eaddd49c75146f5e8a8f59dcb8375ae89a");
  shell(`
    $signer = (Get-AuthenticodeSignature '${join(cable, "vbaudio_cable64_win7.cat")}').SignerCertificate
    [IO.File]::WriteAllBytes('${join(work, "c.cer")}', $signer.Export('Cert'))
    certutil -addstore TrustedPublisher '${join(work, "c.cer")}' | Out-Null
    reg add 'HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone' /v Value /t REG_SZ /d Allow /f | Out-Null
    $setup = Start-Process '${join(hifi, "HiFiCableAsioBridgeSetup.exe")}' -ArgumentList '-i', '-h' -PassThru
    if (!$setup.WaitForExit(60000)) { throw 'o microfone de mentira não instalou' }
    Restart-Service AudioEndpointBuilder, AudioSrv -Force; Start-Service AudioSrv`);
  await until("o microfone de mentira aparecer", 30, () => som("lista").includes(MIC));
  som("principal", MIC);
  // Ele não converte: com as pontas em velocidades diferentes, o próprio microfone mudaria o tom.
  som("velocidade", "Hi-Fi Cable", "48000");
}

/** Aperta teclas como no teclado, para quem estiver na frente. Os números são os que o Windows dá a cada tecla. */
const press = (...keys) =>
  shell(`
    Add-Type 'using System; using System.Runtime.InteropServices; public class Keys {
      [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra); }'
    ${keys.map((key) => `[Keys]::keybd_event(${key}, 0, 0, [UIntPtr]::Zero)`).join("; ")}
    Start-Sleep -Milliseconds 80
    ${keys.toReversed().map((key) => `[Keys]::keybd_event(${key}, 0, 2, [UIntPtr]::Zero)`).join("; ")}`);
const [CTRL, ALT, F9] = [0x11, 0x12, 0x78];
const phrase = () => inWindow(`document.querySelector(".try").innerText`);

await run(async () => {
  mkdirSync(work, { recursive: true });
  await fakeMicrophone();
  const speakers = main("Out");
  check(main("In").startsWith(MIC), `começa no microfone de verdade: ${main("In")}`);

  execFileSync(installer, ["/S"]);
  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open();
  await sleep(20_000);
  await close();
  open();
  await until("ele avisar que falta o microfone virtual", 60, async () => (await text()).includes("Falta o microfone virtual"));
  await until("o botão de instalar", 10, () => click("Instalar microfone virtual"));
  await until("o microfone virtual entrar", 120, async () => !/Falta o microfone|Instalando|Baixando/.test(await text()));
  say(`ok: ele instalou o microfone virtual: ${som("lista").includes(VIRTUAL)}`);
  await sleep(3000);
  check(main("Out") === speakers, `as caixas de som continuam as mesmas: ${main("Out")}`);
  check(main("In").startsWith(MIC), "desligado, os jogos ouvem o microfone de verdade");

  const mouth = spawn(tool, ["toca", MOUTH, String(VOICE), "600"], { stdio: "ignore" });
  try {
    await sleep(1000);
    const pure = heard(3, MIC);
    check(Math.abs(pure.tone - VOICE) <= 2, `a voz de verdade: ${pure.answer}`);
    // Um som que não para, como este, é barulho para a limpeza.
    await until("os ajustes", 20, () => click("Ajustes"));
    await until("sem a limpeza", 20, () => inWindow(`(() => {
      const clean = document.querySelector("[role=switch]");
      if (clean?.checked) clean.click();
      return clean !== null && !clean.checked;
    })()`));
    const key = `[...document.querySelectorAll("button")].find((b) => b.ariaLabel?.startsWith("Ligar e desligar"))`;
    await inWindow(`(${key}.focus(), ${key}.click(), true)`);
    await sleep(500);
    await inWindow(`${key}.dispatchEvent(new KeyboardEvent("keydown", { key: "F9", code: "F9", ctrlKey: true, altKey: true, bubbles: true, cancelable: true })) || true`);
    await until("o atalho ficar guardado", 10, async () => (await text()).includes("Ctrl + Alt + F9"));
    await until("voltar para as vozes", 10, () => click("Voltar para as vozes"));

    await until("gravar uma frase", 20, () => click("Gravar uma frase"));
    await sleep(3000);
    await until("parar de gravar", 10, () => click("Parar de gravar"));
    await until("a frase ficar pronta", 10, async () => (await phrase()).includes("Ouvir a frase"));
    await pick("Demônio");
    await until("a frase tocar na voz escolhida", 10, async () => (await phrase()).trim() === "Parar");
    await until("e terminar", 20, async () => (await phrase()).includes("Ouvir a frase"));
    say("ok: gravou uma frase e ouviu em outra voz");

    await until("ligar", 20, () => click("Ligar a voz"));
    await until("o microfone virtual virar o principal", 20, () => main("In") === VIRTUAL);
    say("ok: ligado, os jogos ouvem o microfone virtual");
    check(startup().includes("--quieto"), "e ele abre com o Windows");
    for (const [name, lowest, highest] of [
      ["Normal", 107, 113],
      ["Masculina sexy", 75, 100],
      ["Feminina suave", 180, 230],
      ["Grave", 82, 93],
      ["Monstro", 50, 75],
      ["Esquilo", 350, 500],
      ["Robô", 105, 115],
    ]) {
      check(await pick(name), `o cartaz da voz "${name}"`);
      await sleep(1000);
      // A primeira gravação acorda o microfone. O que vale é o que vem depois.
      heard(3);
      for (let i = 0; i < 3; i++) {
        const out = openSync(join(work, "fonte.txt"), "w");
        const source = spawn(tool, ["grava", MIC, "6", join(work, "fonte.f32")], { stdio: ["ignore", out, "ignore"] });
        const done = new Promise((end) => source.on("exit", end));
        const voice = heard(5).answer;
        await done;
        closeSync(out);
        console.log(`BURACO ${name} | voz ${voice} | fonte ${readFileSync(join(work, "fonte.txt"), "utf8").trim()}`);
      }
      const { answer, volume, tone } = heard();
      check(volume > 0.02 && tone >= lowest && tone <= highest, `voz "${name}": de ${VOICE} Hz para ${tone} (${answer})`);
    }
    const listening = spawn(tool, ["grava", VIRTUAL, "30", join(work, "longo.f32")], { stdio: "ignore" });
    await until("a tela dizer que está no ar", 15, async () => (await text()).includes("No ar"));
    say("ok: a tela mostra que está no ar");
    const [id] = running();
    const spent = () => Number(shell(`(Get-Process -Id ${id}).TotalProcessorTime.TotalMilliseconds`).replace(",", "."));
    const [before, start] = [spent(), Date.now()];
    await sleep(15_000);
    say(`com a voz no ar, o programa usou ${((100 * (spent() - before)) / (Date.now() - start)).toFixed(1)}% de um núcleo`);
    listening.kill();

    press(CTRL, ALT, F9);
    await until("o atalho desligar a voz", 20, () => main("In").startsWith(MIC));
    press(CTRL, ALT, F9);
    await until("o atalho ligar de novo", 20, () => main("In") === VIRTUAL);
    say("ok: o atalho liga e desliga sem passar pela janela");

    shell(`Stop-Process -Id ${id} -Force`);
    await until("o microfone voltar depois de o programa cair", 20, () => main("In").startsWith(MIC));
    say("ok: se o programa cair, o microfone de verdade volta");

    open();
    await until("ligar de novo sozinho", 40, () => main("In") === VIRTUAL);
    // É o aviso que o Windows manda ao desligar.
    shell(`
      Add-Type 'using System; using System.Runtime.InteropServices; public class End {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string name);
        [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, IntPtr b, uint how, uint ms, out IntPtr r); }'
      $window = [End]::FindWindow('SmoothVoicerFimDaSessao', 'SmoothVoicer'); $r = [IntPtr]::Zero
      if ($window -eq [IntPtr]::Zero) { throw 'sem a janela do aviso' }
      [void][End]::SendMessageTimeout($window, 0x16, [IntPtr]1, [IntPtr]::Zero, 0, 5000, [ref]$r)`);
    check(main("In").startsWith(MIC), "ao desligar o PC, o microfone de verdade volta na hora");
    await until("o programa sair", 20, () => running().length === 0);

    open();
    await until("desligar", 60, () => click("Desligar a voz"));
    await until("o microfone voltar", 20, () => main("In").startsWith(MIC));
    check(!startup(), "desligado, o microfone de verdade volta e ele não abre mais com o Windows");
  } finally {
    mouth.kill();
  }

  await until("os ajustes", 20, () => click("Ajustes"));
  await until("o botão de tirar", 20, () => click("Tirar do PC"));
  await until("tirar o microfone virtual", 20, () => click("Tirar mesmo"));
  await until("ele sair do PC", 90, () => !som("lista").includes("VB-Audio Virtual Cable"));
  await until("a tela saber", 20, async () => (await text()).includes("Falta o microfone virtual"));
  check(main("In").startsWith(MIC), "ele tirou o microfone virtual, e o de verdade continua");
  await uninstall();
});
