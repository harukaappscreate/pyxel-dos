# pyxel-dos（非公式）

**ブラウザで動く [Pyxel](https://github.com/kitao/pyxel) アプリの中で、MS-DOS 4.00 が起動します。DOOM と打って Enter を押すと、[FastDoom](https://github.com/viti95/FastDoom) で、フリーのゲーム [Freedoom](https://freedoom.github.io/) が始まります。音楽と効果音も鳴ります。** ([English](README.md))

### ▶ [ブラウザで開く](https://harukaappscreate.github.io/pyxel-dos/)

[![Pyxel アプリの中の MS-DOS で DOOM と打つと、Freedoom が始まる](images/demo.gif)](https://harukaappscreate.github.io/pyxel-dos/)

起動した後の状態を保存しておいて、見せているのではありません。ゼロから書いた 386 のパソコンが、毎回、ディスクからブートセクター、IO.SYS、MSDOS.SYS、COMMAND.COM を読んで起動します。

> **個人の非公式な作品**です。Microsoft、id Software、FastDoom・Freedoom・DOS/32A・Pyxel の作者とは関係がなく、承認も後援も受けていません。無保証です。
> **元の DOOM のデータは入っていません。** This product uses DOS/32 Advanced DOS Extender technology.

## 遊び方

1. クリックで始めます。少しすると `C:\>` が出ます。
2. `DOOM` と打って Enter を押します。画面の下の「DOOM ⏎」ボタンでも打てます。読み込みに数秒かかります。タイトルは 10 秒ほど止まったままで、そのあと見本のプレイが始まります。Enter を押すとメニューが出ます。
3. 遊びます。`Esc` でメニューが開き、Quit Game で DOS に戻ります。DOS では `DIR`、`TYPE`、`VER` なども使えます。

| キー | ゲームの中では |
|---|---|
| W A S D | 移動（前、左、後ろ、右） |
| マウス（画面をクリックしてから） | 向きを変える。ボタンで撃つ。`Esc` でマウスが戻り、メニューが開く |
| ← → | 向きを変える |
| ↑ ↓ | 前、後ろ |
| ゲームパッドの十字キー | 移動、向きを変える |
| F、マウスのボタン、Ctrl、A ボタン | 撃つ |
| E、スペース、B ボタン | 扉を開ける、スイッチを押す |
| Shift | 走る |
| 1〜7 | 武器を選ぶ |

動きながら撃つときは、F かクリックを使ってください。Mac では Ctrl と矢印キーでデスクトップが切り替わることがあり、Windows と Linux では Ctrl と W でタブが閉じます。
W A S D・E・F がこの働きをするのは、ゲームの画面のときだけです。キーボードの右半分の文字を打ってから 2 秒間は、ふつうの文字になります（チートの言葉を打てるように）。

`DOOM -warp 1 1` と打つと、最初の面からすぐに始まります。

**自分の WAD**：ページにドロップするか、「自分の WAD」で選びます。ページを閉じるまで、Freedoom の代わりにそれで遊べます。29 MB までの IWAD だけです。DOOM の形（面の名前が E1M1 など）と、DOOM II の形（MAP01 など）の両方が使えます。パソコンが起動し直すので、`DOOM` と打ってください。知らない大きさの WAD のときは、続けるかをゲームが英語で聞きます。`Y` を押してください。追加データ（PWAD）は使えません。ブラウザの中だけで使い、どこかへ送るしくみはこのページにありません。
プログラムがディスクに書いた内容は、セーブデータも、ページを閉じると消えます。

## しくみ

| 部分 | 役目 |
|---|---|
| `emulator/` | パソコン本体。Rust で書いて WebAssembly にしました。386（リアルモード、プロテクトモード、仮想 8086 モード、ページング）、メモリー 16 MB、VGA の文字画面と 320×200・256 色、ディスク、タイマー、キーボード、BIOS。小数の計算装置はありません |
| `emulator/src/sound.rs` | サウンドカード。音楽は AdLib の音源 YM3812、効果音は Sound Blaster 2.0、それに PC スピーカー |
| `web/emu.js` | パソコンに時間を配り、画面を組み立て、音をブラウザに予約します |
| `web/main.py` | Pyxel アプリ。画面を 256 色のまま Pyxel の画面へ写し、Pyxel のキーとゲームパッドをパソコンへ送ります |
| `web/disk.img.gz` | ハードディスク。MS-DOS 4.00、FastDoom 1.3.0、Freedoom Phase 1 0.13.0。`tools/make_disk.py` で作ります |
| `web/font.bin` | 文字画面の字。パブリックドメインの東雲フォントから作りました |

パソコンの中の時計は、使っている機械の速さに関係なく、本当の時間に合わせて進みます。遅い機械では、1 秒に出る絵の数が減ります。画面の下の MIPS は、386 が 1 秒に実行する命令の数（100 万個単位）です。

## 動かないもの

- 小数の計算装置、上の 2 つ以外の VGA のモード（16 色は形だけ）、CD-ROM、ジョイスティック、マウスの上下とホイール
- AdLib の音源のリズムモード、Sound Blaster の録音
- セグメントの上限と LOCK は、本物の 386 と同じようには調べません
- ほかの DOS のプログラムは試していません
- スマホ向けではありません。DOOM と打つボタンと、画面のゲームパッドはありますが、試していません

何をどう確かめたかは [CHECKED.md](CHECKED.md)（英語）にあります。

## 自分のパソコンで動かす

このフォルダーで `python -m http.server` を実行して、http://localhost:8000/ を開きます。Pyxel 3.0.8 は、ページが kitao.dev から読み込みます。

作り直すときは、`emulator/` で `cargo build --release --lib --target wasm32-unknown-unknown` を実行すると `web/emu.wasm` になります。`python tools/make_disk.py disk.img` は、要る 3 つの配布物の場所を教え、中身を確かめて、ディスクを作ります（その後 `gzip -9n`）。

## AI の使い方

アイデアと、どういう物にするかの決定は haruka_apps です。プログラムと測定は AI が行いました。最初のパソコンは 1 つの AI が書き、Claude が間違いを見つけて直し、速くして、サウンドカードとページを書きました。

## ライセンス

このプロジェクトのために書いたものは [MIT](LICENSE) です。ディスクには、ほかの人の作品も、それぞれのライセンスで入っています。MS-DOS 4.00（MIT）、FastDoom（GPL-2.0、ソースは [source/](source)）、DOS/32A、Freedoom です。
すべて [THIRD_PARTY.md](THIRD_PARTY.md)（英語）に書いてあります。
