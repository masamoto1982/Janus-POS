# Janus-POS デザイン言語（持ち出し版）

Janus-POS のレジ画面で使っているデザイン言語を、ほかのプロジェクトへそのまま持ち出せる形にまとめたもの。値はすべて `pos/web/src/styles.css`・`law.ts`・`sound.ts`・`main.ts`（2026-12-02 時点、PR #465 のあと）から写した。最後の「CSS 変数ブロック」をコピーすれば、色・濃度・文字・ボタンの段がそのまま使える。

> 同じフォルダの `design-language.md` は `npm run gen:design` が styles.css から作るリポジトリ用の一覧表（コントラスト比の判定つき）。この文書は手書きで、styles.css を変えても自動では追随しない。

## 1. 考え方

- **レゴのように、少ない部品の掛け合わせで組み立てる。** 軸はそれぞれ独立した四つずつで、五つ目は足さない。
  | 軸 | 四つ |
  | --- | --- |
  | 色（色相） | 青・緑・赤・橙（白・黒・グレーは色に数えない無彩色） |
  | 濃度 | 1 淡・2 薄・3 中・4 濃 |
  | 文字サイズ | 特大・強調・大・小 |
  | ボタンの形 | 弱い角丸・強い角丸・タブ・円 |
  | ボタンの大きさ | 特大・大・小・極小 |
- **大きさは px で決めない。** 画面の内幅 W を白銀比 √2 で割った階段 W÷√2ⁿ から選ぶ。実機では画面の幅がそのまま W。
- **色には意味がある。** 塗り分けのためだけに色相を使わない。面を分けたいときは、まず濃度（明るさ）の段で分ける。
- **適用範囲は「アプリの画面の中」だけ。** Janus-POS では周辺機器やシミュレーターの外枠はこの体系に縛っていない。持ち出す先でも、体系を適用する範囲を先に決めておくとよい。

## 2. 色と濃度

### 2.1 四つの色

NPO法人カラーユニバーサルデザイン機構（CUDO）の「カラーユニバーサルデザイン推奨配色セット」の四色を OKLCH で定義し直したもの。色覚の違いがあっても見分けやすい。

| 色 | 元の色 | 意味 |
| --- | --- | --- |
| 青 | #005AFF | 操作できる部品（押せる・打てる） |
| 緑 | #03AF7A | 安全・肯定（操作できる側の画面、済み・完了） |
| 赤 | #FF4B00 | 危険・否定（エラー、操作できない側の画面、非常事態） |
| 橙 | #F6AA00 | 着目・注意喚起（呼び出し、注意のフラグ、警告の背景） |

青と他の色相を混ぜたグラデーションは使わない（濁って見える）。青どうしの組み合わせは調和する。

### 2.2 濃度の作り方

- 濃度3＝その色そのもの（元の色を OKLCH にした値）
- 濃度1（淡）・2（薄）＝白を混ぜて明るさ L を 0.95・0.87 にしたもの（色相は固定）
- 濃度4（濃）＝黒を混ぜて L を 0.44 にしたもの。彩度は 0.13 を上限にする（原色の彩度のままだと積極ボタンの青が目に刺さる）
- グレーは L 0.95・0.87・0.52・0.44（彩度 0）

| | 1 淡 | 2 薄 | 3 中 | 4 濃 |
| --- | --- | --- | --- | --- |
| グレー | `oklch(0.95 0 0)` | `oklch(0.87 0 0)` | `oklch(0.52 0 0)` | `oklch(0.44 0 0)` |
| 青 | `oklch(0.95 0.028 262.2)` | `oklch(0.87 0.072 262.2)` | `oklch(0.542 0.254 262.2)` | `oklch(0.44 0.13 262.2)` |
| 緑 | `oklch(0.95 0.022 162.8)` | `oklch(0.87 0.056 162.8)` | `oklch(0.667 0.144 162.8)` | `oklch(0.44 0.095 162.8)` |
| 赤 | `oklch(0.95 0.034 36.6)` | `oklch(0.87 0.088 36.6)` | `oklch(0.666 0.225 36.6)` | `oklch(0.44 0.13 36.6)` |
| 橙 | `oklch(0.95 0.04 76.6)` | `oklch(0.87 0.103 76.6)` | `oklch(0.791 0.166 76.6)` | `oklch(0.44 0.092 76.6)` |

白 `oklch(1 0 0)`・黒 `oklch(0 0 0)`。アプリ全体の色は OKLCH で書き、混ぜるときも `color-mix(in oklch, …)` を使う。

### 2.3 濃度の役割

| 濃度 | 役割 | 使ってはいけないこと |
| --- | --- | --- |
| 4 濃 | アクセント。文字の色と枠線の色 | 広い面の塗りつぶし（積極ボタンの塗りは例外） |
| 3 中 | 添え字（小テキストの補足：値段・期限・案内の二行目） | 本文の文字、塗りつぶし |
| 2 薄 | 塗りつぶし（濃いめの段、フラグのある行） | 文字、枠線 |
| 1 淡 | 塗りつぶし（明るい段、確認画面） | 文字、枠線 |

コントラスト比（文字と背景）からの制約：

- 濃度4の文字は、どの大きさでも白・濃度1・濃度2のどの背景でも 4.5:1 以上で読める（4.72〜8.26:1）。
- 添え字に使える濃度3は **グレー3（白・濃度1の上で 4.66:1）と青3（4.54:1）だけ**。緑3・赤3・橙3は 13px 前後の文字には足りない（2.40・2.84・1.67:1）ので文字に使わない。色の意味は濃度4の文字・枠線で示し、添え字はグレー3にする。
- 濃度2の背景の上ではグレー3も 3.52:1・青3も 3.43:1 で、小テキストには足りない（特大・強調なら可）。

### 2.4 意味のトークン（どの色をどこに使うか）

| トークン | 値 | 使いどころ |
| --- | --- | --- |
| `--operable-blue` | 青4 | 操作できる部品の文字・枠線・積極の塗り。操作の青は一つだけ（入力欄の枠も呼び鈴の縁もこれ） |
| `--input-hint` | 青2 | 入力欄の入力例（青1 は白・緑1の上で読めないので 2） |
| `--msg-strong` | グレー4 | 案内の一行目、本文の濃い文字 |
| `--msg-weak` | グレー3 | 案内の二行目、添え字 |
| `--border` | グレー3 | 段の境目の線、押せない入力欄の枠 |
| `--off-bg` / `--off-ink` | グレー2 / グレー3 | 押せない部品（グレーアウト） |
| `--ok` | 緑4 | 完了・肯定の文字（照合済みの ✓ など） |
| `--alert-ink` | 赤4 | エラー・否定・警告の文字（釣り銭の取り忘れ、残高不足など） |
| `--alert-bg` | 橙1 | 注意喚起の背景（やわらかい黄） |
| `--alert-note` | 橙4 | 黄の背景に添える小テキスト |
| `--call-soft` / `--alert-deep` | 橙2 | 呼び出し中の濃い黄、注意の段の濃いほう |
| `--sos-head` / `--sos-head-ink` | 赤3 / 白 | 非常事態の点滅（赤の面に白い文字） |
| `--flag-caution` / `--flag-safe` / `--flag-plain` | 橙4 / 緑4 / グレー3 | フラグの文字（注意・済み・その他） |
| `--flag-row` / `--flag-flash` | 橙2 / 橙3 | フラグのある明細の行の色 / 追加した瞬間のフラッシュ |
| `--btn-on` / `--btn-on-ink` | グレー4（操作できる画面では青4） / 白 | 積極の塗り / 積極の文字 |

> Janus-POS の実装では、操作できる部品をいったんグレーで描き、操作できる画面でだけ SVG フィルター（`#ramp`）でグレーの四段を青の四段へ写している（グレー4→青4、グレー3→青3…）。押せない部品は `filter: grayscale(1)`。持ち出し先では、この仕掛けを使わずに青4を直接指定すればよい（下の CSS ブロックはそうしている）。

### 2.5 段の背景（面の塗り分け）

画面を横長の段に分け、隣り合う段は濃度1と2を交互に塗る（グラデーションは使わない）。

| 段 | 濃度 |
| --- | --- |
| 一段目（ヘッダー）・三段目（本文） | 1 淡（`--screen-bg`） |
| 二段目（帯）・四段目（最下段） | 2 薄（`--tier-deep`） |

色相は画面の状態で決める：

| 状態 | 色相 | 理由 |
| --- | --- | --- |
| 操作できる画面 | 緑 1・2 | 肯定 |
| 操作できない画面（相手に見せるだけ） | 赤 1・2 | 否定 |
| 人が見守るだけの画面（監視用） | グレー 1・2 | 冷静さを促す。お客様に見せる画面には無彩色を使わない（購買意欲をそぐ） |
| 呼び出し中・注意を要するモード | 橙 1・2 | 注意喚起 |

## 3. 大きさ

### 3.1 白銀比の階段

基準は画面の内幅 W。Janus-POS のシミュレーターでは W の上限を 512px にしている。

`--sN` ＝ W ÷ √2ⁿ（n＝0〜17）。偶数の段は W の 1/2・1/4・1/8…になる。余白・枠線・角の丸みも、すべてこの段から一番近いものを選ぶ。

| 段 | 式 | W=400 のとき | 主な使いどころ |
| --- | --- | --- | --- |
| s5 | W/5.657 | 70.7 | 特大テキスト、帯の高さ |
| s6 | W/8 | 50 | 特大ボタンの高さ |
| s7 | W/11.314 | 35.4 | 大ボタンの高さ、ヘッダーの高さ |
| s8 | W/16 | 25 | 強調テキスト、小ボタンの高さ |
| s9 | W/22.627 | 17.7 | 大テキスト、極小ボタンの高さ |
| s10 | W/32 | 12.5 | 小テキスト、本文の左右の余白 |
| s11 | W/45.255 | 8.8 | 最小間隔 `--gap`、弱い角丸の上限 |
| s12 | W/64 | 6.25 | タブの上の角 |
| s13 | W/90.51 | 4.4 | 大テキストと小テキストの間 |
| s15 | W/181 | 2.2 | 押したときの縦のずれ、フォーカスの輪 |
| s16 | W/256 | 1.56 | ボタン・入力欄の枠線 |
| s17 | W/362 | 1.1 | 段の境目の線、押したときの横のずれ |

### 3.2 文字サイズ（四段）

| 名前 | 式 | W=400 | 使いどころ |
| --- | --- | --- | --- |
| 特大 `--text-xl` | W/5.657 | 70.7 | 画面の主題（有人レジ／セルフレジ、休止中、呼び出しの用件）。太さ 800、行間 1.15 |
| 強調 `--text-num` | W/16 | 25 | 強調したい数字（合計・点数・残高・番号）、残高不足などの赤い警告 |
| 大 `--text-lg` | W/22.627 | 17.7 | 案内の一行目（太字 700・行間 1.35）、入力欄の数字 |
| 小 `--text-sm` | W/32 | 12.5 | 案内の二行目、本文、明細、ボタンの文字 |

比は 小：大：強調：特大 ＝ 1：√2：2：4√2。体系の外（W がない場所）では 12px・18px・24px・min(16cqi, 96px) を使う。font-size にはこの四つ以外を書かない。

フォント：`system-ui, -apple-system, "Hiragino Sans", "Noto Sans JP", sans-serif`、本文の行間 1.5。数字は `font-variant-numeric: tabular-nums`。

### 3.3 ボタンの大きさ（四段）

| 名前 | 高さ B | W=400 の初期値（幅×高さ） |
| --- | --- | --- |
| 特大 | W/8 | 70.7×50 |
| 大 | W/11.314 | 50×35.4 |
| 小 | W/16 | 35.4×25 |
| 極小 | W/22.627 | 25×17.7 |

- 形の初期値は白銀比（幅＝高さ×√2）。
- 実際の幅は「文字＋左右の余白 B÷4＋枠」。同じ並びで文字数が一文字しか違わないボタンは同じ幅にそろえる。並ぶ数が決まっているボタン（テンキー・商品の単品・−＋・タブ）は段の幅のまま。
- ボタンの中の文字は B から決める：一行なら B÷2、二行（主役＋添え字）なら主役 B÷2√2・添え字 B÷4√2、二行の間は B÷16。
- 文字が収まらないときは文字を縮めず、ボタン（の幅）のほうを変える。

## 4. ボタン

### 4.1 形（四種）

| 形 | 角の丸み | 意味 |
| --- | --- | --- |
| 弱い角丸 | B÷4、ただし上限 W/45.255（大・特大は上限、小・極小は B÷4） | 押すと何かが起きるボタン（積極・消極） |
| 強い角丸 | 999px | 第三のボタン：画面遷移を伴わず案内を出すだけ（案内ボタン、支払方法の選択） |
| タブ | 上の角だけ W/64、下は線に載せる | タブ |
| 円 | 50% | 文字のない記号一つ（ベル・歯車・ページ送りの「<」「>」） |

ボタンではないものは四種の例外：セレクタ（チェックボックス・プルダウン）と入力欄（角を丸めない四角）。

### 4.2 塗り方（形とは独立）

| 塗り方 | 背景 | 文字 | 枠線 |
| --- | --- | --- | --- |
| 積極（進む・決める） | 操作の青（濃度4） | 白 | なし |
| 消極（戻る・やめる・脇役） | なし | 操作の青 | 操作の青 |
| 第三のボタン（強い角丸） | 選ばれていない＝消極、選択中＝積極（太字 700）。もう一度押すと選択を外す | | |
| タブ | 選ばれている＝積極、選ばれていない＝消極 | | |
| 押せない（状態） | グレー2 | グレー3 | グレー3、`filter: grayscale(1)` |

ボタンの意味（進む・戻る）は色でなく塗り方と位置で示す。

### 4.3 押したとき

- **音＋位置が少しずれる、だけ。** 右へ W/362・下へ W/181（W=400 で 1.1px・2.2px）ずれる。
- 色の変化・へこんだ影は使わない。
- タブは押してもずれない。
- 押したときの音：三角波 900Hz・40ms・音量 0.05（Web Audio）。

ほかの効果音（参考）：読み取り＝矩形波 2400Hz・90ms／照合 OK「ピンポン」＝正弦波 1319Hz→1760Hz／エラー「ブブッ」＝矩形波 220Hz を 2 回／決済「シャーン」＝2093・2637・3136・4186・5274Hz の正弦波を 18ms ずつ重ねる。

フォーカス：W/181 の輪を W/181 外側に、操作の青で。

## 5. 入力欄とセレクタ

- 入力欄（数字を打つ欄）：角丸なし・背景は白・枠線は操作の青（押せないときはグレー3）。打ち込んだ数字は右寄せ・太字 600。入力中は外側に W/181 の輪。
- 入力例（placeholder）：青2・小テキスト・欄の中央。打ち込む文字より大きくしない。
- 大きさはボタンと同じ決まりから角の丸みを除いたもの：高さはボタンの四段、文字＝高さ÷2、幅＝一番長く打ったときの文字＋左右の余白 高さ÷4＋枠。
- 数字はテンキーで打つ（テンキーは入力欄にだけ付ける。ボタンには付けない）。決まった中から選ぶものは選択肢で選ばせる。
- セレクタ（プルダウン）：文字は左寄せ、右に ▼（開く印）。

## 6. フラグ

取引を止める要因（阻害因子）にだけ付ける札。確認・入力が済むと外れる。「済み」の札は出さない。

- 札：背景なし・枠線なし・太字 700・小テキスト。文字の色は 注意＝橙4／済み＝緑4／その他＝グレー3。大きさは小ボタンの高さ・幅は小ボタンの白銀比の 2 倍。
- フラグのある行は行ごと橙2（`--flag-row`）。
- 行を追加・数量を変えたときは、橙3（`--flag-flash`）を一瞬出して 0.9 秒で行の色へ戻す（ease-out）。フラグのない行は段の濃いほうの色から透明へ戻す。

## 7. 点滅とフラッシュ

- **拍は画面に一つだけ。** `@property --blink-on`（数値）を 1 秒周期・`steps(1)` で 1 と 0 に切り替え、点滅するものはすべてこの値で `color-mix` する。拍がずれない。
- 点滅は二つの色を行き来させる。「消えている側」を段の色に任せない（段の色を塗り替えたときに別の色の点滅に化ける）。
  | 状態 | 点いている | 消えている |
  | --- | --- | --- |
  | 呼び出し中 | 橙2（濃い黄） | 橙1（薄い黄） |
  | 非常事態 | 赤3＋白い文字 | 橙2 |
- `prefers-reduced-motion: reduce` では点滅を止め、点いている側の色で止める。
- 受け付けなかった理由：画面の上に 1.8 秒重ねる（背景は橙1 を 70%、後ろを W/64 ぼかす、文字は赤4・大＋小）。成功の知らせは同じ形で緑1＋緑4。最初 8% でフェードイン、78% からフェードアウト。

## 8. 文章

- **文末に「。」を付けない。**「、」「・」は使ってよい。
- 案内は二行：一行目＝大テキスト・太字・グレー4、二行目＝小テキスト・グレー3。大は必ず小の上、間は W/90.51（≒4px）。
- 確認・案内画面は、大→小→ボタン（間 W/22.627、W=400 で 17.7）の塊を領域の縦横中央に置く。
- 案内ボタンや選択で出すガイダンスは操作の青の文字。
- 案内文の中の機器名（決済端末・スキャナなど）には下線（太さ 0.1em・下へ 0.18em）。かざす先・入れる先を取り違えないように。
- 二つの画面（店員側・お客様側）に出すときは、両方に出せる一つの言い回しを選ぶ。
- 同じ情報を一つの画面に二度出さない。画面がすでに示している理由は文章で繰り返さない。

## 9. 配置の法則

目立たせたい順に、良い席から座る。良い席とは中央。

1. 目立たせたさは見た目に書いてある：部品の中で一番大きい文字の大きさ。
2. 一番目立たせたいものが主役で中央に座る。同格が複数なら全員が主役。中央は空けない。
3. 向きのある脇役は縁に座る：戻る部品は左、進む部品は右。向きのない脇役は主役の両脇に最小間隔で寄り添う。主役は脇役によって動かない。
4. 同じ種類の部品が続くところは一つの群。群の中は最小間隔（W/45.255）で詰め、部品どうし・部品と縁もそれより近づけない。
5. 群が一行に入らないとき、余地があれば行数が最少で各行がなるべく均等になるよう折り返し、中央にそろえる。余地がなければ部品を縮めて一行に収める。
6. 目立たせたいものほど上・中央。文はボタンより具体的なので上に置く。
7. 対になる二つの画面に同じ部品を出すときは、大きさ・文字サイズをそろえる。

## 10. CSS 変数ブロック

コピーして使える最小のセット。画面の枠（W の基準にしたい要素）に `class="ds-screen"` を付け、その親を `container-type: inline-size` にする。`--W` の上限 512px は好みで変える。

```css
/* ===== Janus-POS デザイン言語：トークン ===== */
@property --W { syntax: "<length>"; inherits: true; initial-value: 400px; }
@property --blink-on { syntax: "<number>"; inherits: true; initial-value: 0; }

:root {
  color-scheme: only light;

  /* 無彩色（色に数えない） */
  --white: oklch(1 0 0); --black: oklch(0 0 0);
  --grey-1: oklch(0.95 0 0); --grey-2: oklch(0.87 0 0); --grey-3: oklch(0.52 0 0); --grey-4: oklch(0.44 0 0);

  /* 四つの色 × 四つの濃度（1 淡・2 薄＝塗り、3 中＝添え字、4 濃＝文字・枠線） */
  --blue-1: oklch(0.95 0.028 262.2); --blue-2: oklch(0.87 0.072 262.2); --blue-3: oklch(0.542 0.254 262.2); --blue-4: oklch(0.44 0.13 262.2);
  --green-1: oklch(0.95 0.022 162.8); --green-2: oklch(0.87 0.056 162.8); --green-3: oklch(0.667 0.144 162.8); --green-4: oklch(0.44 0.095 162.8);
  --red-1: oklch(0.95 0.034 36.6); --red-2: oklch(0.87 0.088 36.6); --red-3: oklch(0.666 0.225 36.6); --red-4: oklch(0.44 0.13 36.6);
  --orange-1: oklch(0.95 0.04 76.6); --orange-2: oklch(0.87 0.103 76.6); --orange-3: oklch(0.791 0.166 76.6); --orange-4: oklch(0.44 0.092 76.6);

  /* 意味のトークン */
  --operable-blue: var(--blue-4);
  --input-hint: var(--blue-2);
  --ink: var(--black);
  --msg-strong: var(--grey-4);
  --msg-weak: var(--grey-3);
  --border: var(--grey-3);
  --off-bg: var(--grey-2); --off-ink: var(--grey-3);
  --btn-on: var(--operable-blue); --btn-on-ink: var(--white);
  --ok: var(--green-4);
  --alert-ink: var(--red-4); --alert-bg: var(--orange-1); --alert-note: var(--orange-4); --alert-deep: var(--orange-2);
  --call-soft: var(--orange-2);
  --sos-head: var(--red-3); --sos-head-ink: var(--white);
  --flag-caution: var(--orange-4); --flag-safe: var(--green-4); --flag-plain: var(--grey-3);
  --flag-row: var(--orange-2); --flag-flash: var(--orange-3);

  /* 段の背景（既定は操作できる画面＝緑） */
  --screen-bg: var(--green-1); --tier-deep: var(--green-2);

  /* 形 */
  --shape-pill: 999px; --shape-round: 50%;

  /* 体系の外（W のない場所）での文字 */
  --text-xl: min(16cqi, 96px); --text-num: 24px; --text-lg: 18px; --text-sm: 12px;
  --gap: 6px;
}

.ds-screen {
  --W: min(100cqi, 512px);
  --silver: 1.4142;
  /* 白銀比の階段 W÷√2ⁿ */
  --s0: calc(var(--W) / 1); --s1: calc(var(--W) / 1.414); --s2: calc(var(--W) / 2); --s3: calc(var(--W) / 2.828);
  --s4: calc(var(--W) / 4); --s5: calc(var(--W) / 5.657); --s6: calc(var(--W) / 8); --s7: calc(var(--W) / 11.314);
  --s8: calc(var(--W) / 16); --s9: calc(var(--W) / 22.627); --s10: calc(var(--W) / 32); --s11: calc(var(--W) / 45.255);
  --s12: calc(var(--W) / 64); --s13: calc(var(--W) / 90.51); --s14: calc(var(--W) / 128); --s15: calc(var(--W) / 181.019);
  --s16: calc(var(--W) / 256); --s17: calc(var(--W) / 362.039);
  /* 文字 四段：小 1・大 √2・強調 2・特大 4√2 */
  --text-xl: var(--s5); --text-num: var(--s8); --text-lg: var(--s9); --text-sm: var(--s10);
  /* ボタン 四段（高さ B、幅の初期値は B×√2） */
  --btn-xl-h: var(--s6); --btn-xl-w: calc(var(--btn-xl-h) * var(--silver));
  --btn-h: var(--s7);    --btn-w: calc(var(--btn-h) * var(--silver));
  --btn-md-h: var(--s8); --btn-md-w: calc(var(--btn-md-h) * var(--silver));
  --btn-sm-h: var(--s9); --btn-sm-w: calc(var(--btn-sm-h) * var(--silver));
  /* 間隔・線・形 */
  --gap: var(--s11);
  --frame: var(--s16);       /* ボタン・入力欄の枠 */
  --hairline: var(--s17);    /* 段の境目 */
  --shape-soft: var(--s11);  /* 弱い角丸の上限。小・極小は B÷4（下の規則） */
  --shape-tab: var(--s12) var(--s12) 0 0;
  /* 段の高さ（ヘッダー 1：帯 2：本文 10：最下段 3） */
  --head-h: var(--s7); --band-h: var(--s5); --tier3-h: calc(var(--head-h) * 10); --items-h: calc(var(--head-h) * 3);

  font: var(--text-sm)/1.5 system-ui, -apple-system, "Hiragino Sans", "Noto Sans JP", sans-serif;
  color: var(--ink);
  background: var(--screen-bg);
}

/* 画面の状態で段の色相を変える */
.ds-screen.is-readonly { --screen-bg: var(--red-1);    --tier-deep: var(--red-2); }
.ds-screen.is-monitor  { --screen-bg: var(--grey-1);   --tier-deep: var(--grey-2); }
.ds-screen.is-alert    { --screen-bg: var(--alert-bg); --tier-deep: var(--alert-deep); }
.ds-tier-light { background: var(--screen-bg); }
.ds-tier-deep  { background: var(--tier-deep); }

/* ===== 部品 ===== */
.ds-screen button {
  box-sizing: border-box; cursor: pointer; font: inherit; line-height: 1;
  height: var(--btn-md-h); padding: 0 calc(var(--btn-md-h) / 4);
  border: var(--frame) solid transparent; border-radius: min(var(--btn-md-h) / 4, var(--shape-soft));
  font-size: calc(var(--btn-md-h) / 2);
  /* 積極（既定） */
  background: var(--btn-on); color: var(--btn-on-ink);
}
.ds-screen button.xl { height: var(--btn-xl-h); padding: 0 calc(var(--btn-xl-h) / 4); font-size: calc(var(--btn-xl-h) / 2); border-radius: var(--shape-soft); }
.ds-screen button.lg { height: var(--btn-h);    padding: 0 calc(var(--btn-h) / 4);    font-size: calc(var(--btn-h) / 2);    border-radius: var(--shape-soft); }
.ds-screen button.xs { height: var(--btn-sm-h); padding: 0 calc(var(--btn-sm-h) / 4); font-size: calc(var(--btn-sm-h) / 2); border-radius: calc(var(--btn-sm-h) / 4); }
/* 二行（主役＋添え字） */
.ds-screen button:has(> b + small) { display: inline-flex; flex-direction: column; align-items: center; justify-content: center; }
.ds-screen button > b     { font-size: calc(1em / var(--silver)); line-height: 1; }
.ds-screen button > small { font-size: calc(1em / (2 * var(--silver))); line-height: 1; margin-top: calc(2em / 16); }
/* 消極 */
.ds-screen button.neg { background: transparent; color: var(--operable-blue); border-color: var(--operable-blue); }
/* 第三のボタン（案内・選択）：強い角丸、選択中は積極 */
.ds-screen button.guide { border-radius: var(--shape-pill); background: transparent; color: var(--operable-blue); border-color: var(--operable-blue); }
.ds-screen button.guide.on { background: var(--btn-on); color: var(--btn-on-ink); border-color: var(--btn-on); font-weight: 700; }
/* 円（記号一つ） */
.ds-screen button.round { width: var(--btn-md-h); padding: 0; border-radius: var(--shape-round); background: transparent; color: var(--operable-blue); border-color: var(--operable-blue); font-size: var(--text-lg); font-weight: 700; }
/* 押したとき：位置が少しずれるだけ。色・影は変えない（音は JS で） */
.ds-screen button:not(:disabled):active { transform: translate(var(--s17), var(--s15)); }
.ds-screen button:focus-visible { outline: var(--s15) solid var(--operable-blue); outline-offset: var(--s15); }
/* 押せない */
.ds-screen button:disabled { background: var(--off-bg); color: var(--off-ink); border-color: var(--border); filter: grayscale(1); cursor: not-allowed; }

/* タブ：下の線に載せ、押してもずれない */
.ds-screen .tabs { display: flex; gap: var(--gap); align-items: flex-end; border-bottom: var(--frame) solid var(--border); }
.ds-screen button.tab { border-radius: var(--shape-tab); border: var(--frame) solid var(--operable-blue); border-bottom: none; background: transparent; color: var(--operable-blue); }
.ds-screen button.tab.on { background: var(--btn-on); color: var(--btn-on-ink); border-color: var(--btn-on); font-weight: 700; }
.ds-screen button.tab:active { transform: none; }

/* 入力欄：四角・白の背景・操作の青の枠 */
.ds-screen :is(input, select) {
  box-sizing: border-box; height: var(--btn-md-h); padding: 0 calc(var(--btn-md-h) / 4); font: inherit; font-size: calc(var(--btn-md-h) / 2); line-height: 1;
  border-radius: 0; border: var(--frame) solid var(--operable-blue); background: oklch(1 0 0); color: var(--ink);
}
.ds-screen input { text-align: right; font-weight: 600; font-variant-numeric: tabular-nums; }
.ds-screen input::placeholder { color: var(--input-hint); opacity: 1; font-size: min(1em, var(--text-sm)); font-weight: 400; text-align: center; }
.ds-screen select { text-align: left; }
.ds-screen :is(input, select):disabled { border-color: var(--border); }

/* 案内（一行目＝大、二行目＝小。文末に「。」を付けない） */
.ds-screen .msg { display: flex; flex-direction: column; align-items: center; gap: var(--s13); text-align: center; }
.ds-screen .msg .big   { margin: 0; color: var(--msg-strong); font-size: var(--text-lg); font-weight: 700; line-height: 1.35; }
.ds-screen .msg .small { margin: 0; color: var(--msg-weak);   font-size: var(--text-sm); }
.ds-screen .msg .guide { color: var(--operable-blue); }
.ds-screen .xl-title { color: var(--msg-strong); font-size: var(--text-xl); font-weight: 800; line-height: 1.15; letter-spacing: 0.04em; }
.ds-screen .num { font-size: var(--text-num); font-weight: 700; font-variant-numeric: tabular-nums; }
.ds-screen .error { color: var(--alert-ink); }
.ds-screen u.device { text-decoration-thickness: 0.1em; text-underline-offset: 0.18em; }

/* フラグ */
.ds-screen .flag { display: inline-flex; align-items: center; justify-content: center; height: var(--btn-md-h); padding: 0 var(--s15); font-size: var(--text-sm); font-weight: 700; color: var(--flag-plain); background: transparent; border: none; white-space: nowrap; }
.ds-screen .flag.caution { color: var(--flag-caution); }
.ds-screen .flag.safe    { color: var(--flag-safe); }
.ds-screen tr.flagged > td { background: var(--flag-row); }
@keyframes ds-line-flash { from { background: var(--tier-deep); } to { background: transparent; } }
@keyframes ds-flag-flash { from { background: var(--flag-flash); } to { background: var(--flag-row); } }
.ds-screen tr.flash > td { animation: ds-line-flash .9s ease-out; }
.ds-screen tr.flagged.flash > td { animation: ds-flag-flash .9s ease-out; }

/* 点滅：拍は画面に一つ（--blink-on が 1 と 0 を行き来する） */
.ds-screen.blink { animation: ds-blink 1s steps(1) infinite; }
@keyframes ds-blink { 0% { --blink-on: 1; } 50% { --blink-on: 0; } }
.ds-screen .calling { background: color-mix(in oklch, var(--call-soft) calc(var(--blink-on) * 100%), var(--alert-bg)); }
.ds-screen .sos     { background: color-mix(in oklch, var(--sos-head) calc(var(--blink-on) * 100%), var(--call-soft));
                      color: color-mix(in oklch, var(--sos-head-ink) calc(var(--blink-on) * 100%), currentColor); }

@media (prefers-reduced-motion: reduce) {
  .ds-screen.blink { animation: none; --blink-on: 1; }
  .ds-screen tr.flash > td, .ds-screen tr.flagged.flash > td { animation: none; }
}
```

押したときの音（Web Audio、最初のタップで `AudioContext` を作って resume しておく）：

```js
function tone(ctx, freq, start, dur, type, gain) {
  const t = ctx.currentTime + start, osc = ctx.createOscillator(), g = ctx.createGain();
  osc.type = type; osc.frequency.value = freq;
  g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(gain, t + 0.005); g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  osc.connect(g).connect(ctx.destination); osc.start(t); osc.stop(t + dur + 0.02);
}
const beepPress = (ctx) => tone(ctx, 900, 0, 0.04, "triangle", 0.05);
const beepError = (ctx) => { tone(ctx, 220, 0, 0.16, "square", 0.07); tone(ctx, 220, 0.2, 0.22, "square", 0.07); };
const chimeOk   = (ctx) => { tone(ctx, 1319, 0, 0.18, "sine", 0.09); tone(ctx, 1760, 0.16, 0.32, "sine", 0.09); };
```

### 持ち出すときの注意

- Janus-POS 本体はボタンの幅を JavaScript（`law.ts` の fitText）で「文字＋余白＋枠」に合わせ、一文字差のボタンを同じ幅にそろえている。上の CSS はその代わりに `padding` で文字なりの幅にしているだけなので、並びの幅をそろえたいときは個別に指定する。
- 弱い角丸の「B÷4、上限 W/45.255」は CSS では `min()` で書いた。大・特大は上限、小・極小は B÷4 になる。
- 謝辞：四つの色は CUDO「カラーユニバーサルデザイン推奨配色セット」をもとにしている。持ち出し先でも出典を書いておくとよい。
