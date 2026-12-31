// Joga em um ArcaneMP de mentira, em um Windows de verdade: confere se o modo leve muda a pasta certa, se o
// vigia reconhece o jogo e quanto o Smoth RunVoice gasta com ele aberto.
//
//   node teste-arcanemp.mjs <instalador> <versão> [--so-mede]
//
// Com --so-mede, só mostra os números, para comparar com uma versão antiga.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { check, close, data, installed, open, program, readExam, run, say, shell, text, turnOn, uninstall, until } from "./teste-apoio.mjs";

const [installer, version, onlyMeasures] = process.argv.slice(2);
const local = process.env.LOCALAPPDATA;
const saved = join(local, "Hogwarts Legacy", "ArcaneMP", "Saved");
const config = join(saved, "Config", "WindowsNoEditor");
const ini = join(config, "GameUserSettings.ini");
const engine = join(config, "Engine.ini");
const sav = join(saved, "SaveGames", "76561190000000000", "SavedUserOptions.sav");
const client = join(local, "ForgeLauncher", "hogwartsmp", "1.0.0");
const game = join(client, "ArcaneMPLauncher.exe");
const torrent = join(local, "qBittorrent", "qbittorrent.exe");
const crash = join(saved, "Crashes", "UE4CC-Windows-1", "CrashContext.runtime-xml");
const toFront = join(client, "frente.txt");
const records = join(data, "jogos");

const settings = readFileSync(new URL("../crates/core/tests/dados/GameUserSettings.ini", import.meta.url));

/** Um arquivo salvo da Unreal com os ajustes dentro, como o jogo grava. */
function save(content) {
  const number = (value) => {
    const bytes = Buffer.alloc(4);
    bytes.writeInt32LE(value);
    return bytes;
  };
  const name = (value) => Buffer.concat([number(value.length + 1), Buffer.from(`${value}\0`)]);
  return Buffer.concat([
    Buffer.from("GVAS"), number(2), name("SavedUserOptions"),
    name("SettingsData"), name("ArrayProperty"), number(content.length + 4), number(0),
    name("ByteProperty"), Buffer.alloc(1), number(content.length), content, name("None"), number(0),
  ]);
}

/** Um programa que fica em tela cheia, ou só aberto, com o nome que for preciso. */
function build(path) {
  shell(`
    Add-Type -OutputType WindowsApplication -OutputAssembly '${path}' -ReferencedAssemblies System.Windows.Forms, System.Drawing @"
      using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Windows.Forms;
      public class Fake {
        [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
        [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
        [STAThread] public static void Main(string[] arguments) {
          if (arguments.Length == 0) System.Threading.Thread.Sleep(-1);
          var window = new Form { Text = "Hogwarts Legacy", FormBorderStyle = FormBorderStyle.None, WindowState = FormWindowState.Maximized, BackColor = Color.Black };
          var timer = new Timer { Interval = 300 };
          timer.Tick += delegate {
            if (!File.Exists(arguments[0])) return;
            File.Delete(arguments[0]);
            // O Windows só deixa vir para a frente quem acabou de receber uma tecla.
            keybd_event(0x12, 0, 0, UIntPtr.Zero);
            SetForegroundWindow(window.Handle);
            keybd_event(0x12, 0, 2, UIntPtr.Zero);
          };
          timer.Start();
          Application.Run(window);
        }
      }
"@`);
}

/** Abre pelo Windows, como a pessoa. Aberto por este teste, tudo pareceria parte do jogo, e o vigia pouparia. */
const start = (path, ...rest) => {
  const list = rest.length ? `-ArgumentList ${rest.map((one) => `'"${one}"'`).join(", ")}` : "";
  return Number(shell(`(Start-Process '${path}' ${list} -PassThru).Id`));
};
/** De quem é a janela da frente. */
const front = () =>
  shell(`
    Add-Type 'using System; using System.Runtime.InteropServices; public class F { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint id); }'
    $id = 0; [void][F]::GetWindowThreadProcessId([F]::GetForegroundWindow(), [ref]$id); (Get-Process -Id $id).ProcessName`);
async function play() {
  writeFileSync(toFront, "");
  await until("o jogo ficar na frente", 30, () => front() === "ArcaneMPLauncher");
}

/** Tudo o que é do Smoth RunVoice: os dois programas e as partes da janela. */
function footprint() {
  return JSON.parse(
    shell(`
      $ids = @(Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'SmothRunVoice.exe' -or ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -match 'rodaleve') } | ForEach-Object ProcessId)
      $cpu = 0; $window = 0
      foreach ($p in Get-Process -Id $ids -ErrorAction SilentlyContinue) {
        $cpu += $p.TotalProcessorTime.TotalMilliseconds
        if ($p.ProcessName -eq 'msedgewebview2') { $window++ }
      }
      $ram = 0
      Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | ForEach-Object { $ram += $_.WorkingSetPrivate }
      @{ cpu = $cpu; ram = $ram / 1MB; all = $ids.Count; window = $window } | ConvertTo-Json -Compress`),
  );
}
async function measure() {
  const before = footprint();
  const since = Date.now();
  await sleep(60_000);
  const after = footprint();
  const minutes = (Date.now() - since) / 60_000;
  const cpu = (after.cpu - before.cpu) / minutes;
  const share = (100 * cpu) / 60_000 / availableParallelism();
  say(
    `Smoth RunVoice ${version} com o ArcaneMP na frente: ${after.ram.toFixed(1)} MB de memória em ${after.all} programas ` +
      `(${after.window} da janela), ${Math.round(cpu)} ms de processador por minuto (${share.toFixed(2)}% deste PC)`,
  );
  return { ram: after.ram, share, window: after.window };
}
const held = () => {
  const path = join(records, "vigia-segurados.json");
  return existsSync(path) ? JSON.parse(readFileSync(path, "utf8")).map((one) => one.name) : [];
};

/** Uma queda de uma hora atrás, como o jogo grava, com o que é da pessoa junto. */
const crashed = `<FGenericCrashContext><RuntimeProperties><UserName>fulano</UserName><CrashType>GPUCrash</CrashType>
<ErrorMessage>LowLevelFatalError DXGI_ERROR_DEVICE_REMOVED</ErrorMessage><SecondsSinceStart>2495</SecondsSinceStart>
<TimeOfCrash>${(BigInt(Date.now() - 3_600_000) + 62_135_596_800_000n) * 10_000n}</TimeOfCrash>
</RuntimeProperties></FGenericCrashContext>`;

await run(async () => {
  for (const [path, content] of [[ini, settings], [sav, save(settings)], [crash, crashed]]) {
    mkdirSync(join(path, ".."), { recursive: true });
    writeFileSync(path, content);
  }
  for (const path of [game, torrent]) {
    mkdirSync(join(path, ".."), { recursive: true });
    build(path);
  }

  execFileSync(installer, ["/S"]);
  check(installed() === version, `a ${version} instalou`);
  // Na primeira vez, o WebView2 ainda está se preparando e às vezes não responde ao teste.
  open();
  await sleep(20_000);
  await close();
  open();
  await turnOn();

  const changed = !readFileSync(ini).equals(settings);
  if (onlyMeasures) {
    say(`Smoth RunVoice ${version}: o modo leve ${changed ? "mudou" : "NÃO mudou"} a pasta do ArcaneMP`);
  } else {
    const value = (path, key) => readFileSync(path, "latin1").match(new RegExp(`^${key}=(.*?)\\r?$`, "m"))?.[1];
    check(changed && value(ini, "sg.TextureQuality") === "0", "o modo leve mudou a pasta do ArcaneMP");
    check(value(engine, "r\\.SkeletalMeshLODBias") === "2", "e deixou as pessoas mais simples");
    const text = readFileSync(sav).toString("latin1").match(/\[\/Script[^]*InGame=\w+(\r?\n)?/)[0];
    check(
      value(sav, "sg.TextureQuality") === "0" && readFileSync(sav).equals(save(Buffer.from(text, "latin1"))),
      "e a segunda cópia dos ajustes, com os tamanhos certos",
    );
    const exam = await readExam();
    check(
      /O ArcaneMP caiu 1 vez nos últimos 7 dias, depois de 41 min: a placa de vídeo parou de responder/.test(exam),
      "o exame explicou a última queda do ArcaneMP",
    );
  }

  start(torrent);
  const playing = start(game, toFront);
  await play();
  if (onlyMeasures) {
    await sleep(65_000);
    await measure();
    say(`Smoth RunVoice ${version}: segurou ${held().join(", ") || "nada"} com o ArcaneMP na frente`);
  } else {
    await until("o vigia segurar o torrent", 20, () => held().includes("qbittorrent.exe"));
    check(!held().some((name) => /arcane/i.test(name)), "o vigia reconheceu o ArcaneMP e segurou só o torrent");
    await until("a janela sair da memória", 40, () => footprint().window === 0);
    say("ok: a janela do Smoth RunVoice saiu da memória sozinha");
    await sleep(60_000);
    const { ram, share } = await measure();
    check(ram < 20 && share < 0.5, "menos de 20 MB e de meio por cento do processador com o jogo aberto");

    open();
    const seen = await until("a janela abrir de novo no meio do jogo", 60, async () =>
      (await text()).match(/(Jogando ArcaneMP|ArcaneMP aberto)/)?.[0],
    );
    check(seen, `chamado de novo, ele mostra: ${seen}`);
    await play();
    await until("a janela sair da memória outra vez", 40, () => footprint().window === 0);
    process.kill(playing);
    await until("o vigia perceber que o jogo fechou", 60, () => held().length === 0);
    // Primeiro ele solta os programas, e só depois anota a partida.
    const last = await until("ele anotar a partida", 20, () =>
      JSON.parse(readFileSync(join(records, "vigia.json"), "utf8")).last,
    );
    check(last.name === "ArcaneMP" && last.held.includes("qbittorrent"), `última partida: ${last.name}`);

    execFileSync(program, ["--desfaz"]);
    check(readFileSync(ini).equals(settings), "desfazer devolveu os ajustes do ArcaneMP");
    check(readFileSync(sav).equals(save(settings)) && !existsSync(engine), "byte por byte, nos três arquivos");
  }
  shell("Stop-Process -Name ArcaneMPLauncher, qbittorrent -Force -ErrorAction SilentlyContinue; exit 0");
  await uninstall();
});
