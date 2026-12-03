# csvx 路线图队列（PO 核实版）

> 写于 2026-12-03 16:46–17:10（Asia/Shanghai）。
> 口径来源：`progress.md` 路线图区（第 2205–2305 行）的 8 个未完成项 + 最近 3 条 Round（1578 / 1577 / 1576）。
> 核实方式：只读 `timeout` 包裹的 grep/sed/git log/自测脚本，**未跑** `npm test`、未跑全量 gate（避免和并行角色抢资源）。
> 当前基线数字：`python3 scripts/check_night_checkpoint.py` → `night_checkpoint=current round=1578 open=8`；
> 前端全套 **826/826**（R1578）、`npm run test:jump` **32/32**（R1577）、`cargo test -p csvx-cli --test docs` **25/25**。
> 边界：本文件是 PO 唯一可写文件；`progress.md` / 源码 / 测试 / `package.json` 一律不改。

## 0. 一页速览

| # | 区 | 结构标签 | 核实结论 | 建议动作 | 负责人 | 顺序 |
|---|---|---|---|---|---|---|
| 1 | GR 手动拖拽列宽后的跟随 | 交互 | **已不成立**：真实指针拖拽已落地（GY），手动宽度跟随已被 E2E 覆盖（GQ/GS），两者同源（渲染时读 `th.offsetWidth`） | **关闭** | 产品（建议 lead 勾 progress） | 0 |
| 2 | HS 证据历史纳入 gate 产物 | 质量保障 | **仍成立**：只在本地生成并提交，guard 只校验「最后一轮是否等于 progress 最新轮」，没有单调性/可解释性判据；macOS CI 仅在 `crates/**` 变更时触发，docs-only 改动不会跑 | 拆 1 步 | lead / 基础设施（`scripts/` 顶层，TEAM 未派给四角色） | 5 |
| 3 | HP 视觉基线纳入 CI 路径 | 质量保障 | **仍成立**：`ci.yml` 无任何 node/前端/视觉步骤；`macos.yml` 只跑 `gate.sh`，视觉阶段在 Chrome/平台不匹配时**跳过**（基线标记 `Chrome/158.0.8127.37` + `darwin`），且不产出报告 | 拆 1 步 | 测试 QA | 4 |
| 4 | IX 负载抖动 | 可靠性 | **仍成立但很窄**：Round 1516 修掉非法 JSON/失败自解释/临时文件隔离后 14 连跑无复发；仍缺「可复跑的连跑证据」，且两个具名偶发测试还在 | 拆 1 步（20 连跑） | 后端 BE | 3 |
| 5 | LF 横向滚动边界提示 | 用户界面 | **已不成立**：右/左溢出提示、`›`/`‹` 贴边箭头、冻结分隔线都已交付并有 E2E | **关闭** | 产品（建议 lead 勾 progress） | 0 |
| 6 | LW 拖到底到不了表尾 | 性能/UI | **仍成立，且已有在途纯函数**：`scrollmap.ts`（11 条单测）在 git status 里未提交，`DataTable` 尚未引用 | 拆 3 步（纯函数→接线→E2E） | 前端 FE（A/B）+ 测试 QA（C） | 1–2 |
| 7 | KL 分卷导出的打包 ZIP | 数据流 | **仍成立**：`buildZip` 已存在但只服务「视图包」（175,677 B / 3 文件），分卷对话框没有 ZIP 选项；后端有 `pack_zip` 可复用 | 拆 3 步（量→纯函数→入口/E2E） | 后端 BE + 前端 FE + 测试 QA | 6 |
| 8 | IN 视觉基线「谁该更新」 | 质量保障 | **本轮已落地、待一条命令验收**：`visualjudge.mjs`（10 条单测）+ `check_visual_e2e.mjs` 已接线，打印 `verdicts same/suspect/changed` | **关闭（验收后）** | 测试 QA | 0 |

结论：8 项里 **3 项建议关闭**（GR / LF / IN），**5 项仍成立**并各自拆成 25–40 分钟的小步。

## 1. 建议关闭（3 项，含证据）

### 1.1 区 GR 手动拖拽列宽后的跟随 → 关闭

- 原缺口：headless 不能可靠拖手柄，真实拖拽未经 E2E，跟随只在「存储注入」下验过。
- 现状证据：
  - 真实指针拖拽已用 CDP `Input.dispatchMouseEvent` 打通：`frontend/scripts/check_filteredit_e2e.mjs:798-861`，实测列宽 **277→337px**（Round 1461 / 区 GY）。
  - 手动宽度（同一存储键写入）下的跟随仍被断言：同文件 `:690-729`，`scrollLeft > 0 && visible === true`。
  - 列宽来源优先级（手动/存盘 > 自适应 > 默认）已由 区 GS 固定，`:686` 断言自适应后同样跟随（E2E **58/58**、**60/60**）。
- 为什么可以关：跟随读的是渲染时表头 `th.offsetWidth`，与宽度来源无关；「真实拖拽」与「跟随」两个事实分别有断言，组合路径没有独立逻辑分支。
- 残留（可选，不阻塞关闭）：若要一条端到端断言，可在 GY 的拖拽段后追加 `scrollLeft > 0`（预计 +1 check，`check_filteredit_e2e.mjs` 71→72）。
- 字段补全：用户可见价值=拖宽列后键盘/跳转仍能看见光标格；依赖=GY（真实拖拽）+ GQ/GS（跟随与宽度优先级）；负责人=前端 FE（若做残留）；建议顺序=0（关闭，不占工时）；风险=无。

### 1.2 区 LF 横向滚动的边界提示 → 关闭

- 原缺口：左右到边没有视觉提示、冻结区与滚动区交界处没有阴影。
- 现状证据：
  - 纯逻辑与文案：`frontend/src/lib/scrollcue.ts`（`overflowEdges` 2px 容差、`overflowHint` 三种人话），单测 `frontend/tests/scrollcue.test.mjs` **9 条**。
  - 可见呈现：区 GU 的 `›`/`‹` 贴边箭头（`pointer-events: none`），E2E **66/66**；区 GT 的 `data-more-left/right` + 提示文案，E2E **62/62**。
  - 交界处：区 GM 的组合规则同时给冻结线（`1px`）与选中环；视觉基线里已有 `frozen-divider` 状态（`visual-baselines.json` 两个状态：`grid-with-cursor`、`frozen-divider`，阈值 `0.001`）。
- 为什么可以关：原验收句「滚到最右时用户能看出到头了」已被 GT/GU 的箭头 + 文案 + E2E 覆盖。
- 字段补全：用户可见价值=宽表边缘不再「看起来没有更多列」；依赖=GT/GU/GM/HG；负责人=前端 FE（残留）；建议顺序=0；风险=无。

### 1.3 区 IN 视觉基线「谁该更新」→ 关闭（待 1 条命令验收）

- 原缺口：样式变了只能靠人看图决定是否重定基线。
- 现状证据（本轮工作树内，未提交，属 QA 在途）：
  - `frontend/scripts/lib/visualjudge.mjs`：三判词 `same / suspect / changed`，`suspect` 专门表示「CSS 未变但像素动了」，并给出「先重跑、别急着重定」的建议；单测 `frontend/tests/visualjudge.test.mjs` **10 条**。
  - `frontend/scripts/check_visual_e2e.mjs:18,335-367` 已接线：逐状态打印 `verdict=`，末尾汇总 `verdicts same=N suspect=N changed=N`，`changed` 时要求先看 CSS diff，`suspect` 时要求先重跑。
- 关闭前验收（QA/lead 跑一条即可）：
  `timeout 240 bash -c 'cd frontend && npm run test:visual'` → 期望 `visual: verdicts same=2 suspect=0 changed=0` + `2/2 visual checks passed`；`node --test tests/visualjudge.test.mjs` **10/10**。
- 残留：若以后 CI 上平台不匹配，先修区 HP；本项判据本身已闭环。
- 字段补全：用户可见价值=样式变了不再靠人看图猜；依赖=HG/IM/HJ；负责人=测试 QA（在途）；建议顺序=0（验收后关闭）；风险=`suspect` 是「先重跑」而非自动重定，阈值 0.001 不得放宽。

## 2. 仍成立（5 项拆解）

### 2.1 区 LW 拖到底也到不了表尾（最高用户价值，也最硬）

- 用户可见价值：big.csv（5,000,000 行）拖滚动条到底只能到 **1,369,569 行（27%）**，后面 360 万行拖不到；直接决定「大表能不能当工作台用」。
- 事实：Chrome `scrollHeight` 上限 **33,554,430px**；5,000,000 × 24.5px = **122.5M px**。
- 依赖：区 LC/GO 的实测行高 24.5（不是配置 25）；区 LB 的 scroll-anchoring 修复（拖滚动条不许跑飞）。
- 涉及文件：`frontend/src/lib/scrollmap.ts`（在途）、`frontend/src/components/DataTable.tsx`、`frontend/scripts/check_jump_e2e.mjs`。
- **渐进方案（按风险从低到高，每步都可单独验收）**

| 步 | 内容 | 负责人 | 文件范围 | 验收命令与数字 | 风险 |
|---|---|---|---|---|---|
| LW-A | 纯函数核验：`contentHeight / isCompressed / maxScrollTop / rowFromScrollTop / scrollTopForRow / clampRow`，压缩域映射到全行域 | 前端 FE | `frontend/src/lib/scrollmap.ts`、`frontend/tests/scrollmap.test.mjs` | `timeout 120 node --test tests/scrollmap.test.mjs` → **11/11**；含 5,000,000 行时 `scrollTopForRow(4999999) ≤ MAX_SCROLL` 且 `rowFromScrollTop` 回程 ±1 行 | 纯算术；注释已警告「只在 onScroll 调用会与 spacer 失同步」，必须先定契约 |
| LW-B | 接线：用压缩域驱动滚动条高度与 `scrollTop → 首行` 映射，保持渲染仍按真实行高；跳行（`goto`/状态栏）改走同一映射 | 前端 FE | `frontend/src/components/DataTable.tsx`（+ 复用 scrollmap，不改 `frontend/scripts/**`） | `timeout 300 npm test` → 前端 **826+11** 全绿（`scrollmap.test.mjs` 由 lead 登记进 `package.json`）；`timeout 240 npm run test:jump` → **32/32** 不降；跳末行 `scrollTop = maxScrollTop` 后第 5,000,000 行可见 | spacer 与映射两处高度定义不一致会造成「跳后漂移」；区 LB 的 anchoring 断言 `|drift| ≤ 4px` 必须继续绿 |
| LW-C | E2E 钉死：拖到底（`scrollTop = wrap.scrollHeight`）后断言末行可见、首帧 ≤300ms；重复 3 次漂移 0px；并保留现有 14 条大跳断言 | 测试 QA | `frontend/scripts/check_jump_e2e.mjs` | `timeout 240 npm run test:jump` → **36/36**（32 + 4）；`lastRowId=5000000`、`firstPaint ≤ 300ms`（当前最差 35ms） | headless 拖滚动条只能赋值不能真拖；用 `scrollTop` 赋值 + `scroll` 事件判定，别用「有行可见」假绿 |

- 备选（若 LW-B 抖动不可接受，按顺序降级）：
  1. **按行号锚定 + 「跳到行」对话框**（已有 goto 能力）：拖到底后自动把窗口锚到末行，接受「滚动条位置不连续」；
  2. **分段虚拟高度**：把 5,000,000 行切成 N 段，每段独立滚动容器，段间用「继续」按钮衔接；
  3. **拖到底继续加载**：到底事件后整体平移窗口并保持视觉连续（实现最复杂，最后考虑）。
- 验收数字：拖到底到第 **5,000,000** 行、首帧 **≤300ms**、`scrollHeight ≤ 33,554,430` 仍成立。

### 2.2 区 IX 负载抖动（1 步，先要证据再谈修）

- 用户可见价值：间接——gate 偶发红会掩盖真回归（Round 1516 两个具名测试都是负载下偶发）。
- 现状：Round 1516 后 14 连跑无复发；但「14 次」不可由一条命令复跑。
- 依赖：`crates/cli/tests/cli.rs:22589` `gate_accepts_a_directory_of_csv_files`、`:22635` `gate_directory_can_require_global_uniqueness`。
- 涉及文件：`crates/cli/tests/cli.rs`（仅上述两个测试；不碰引擎源码）。
- 拆解：先连跑取证，再决定是否需要改端口/临时目录（`free_addr` bind-then-drop 竞态是已知模式，见 Round 1516 记录）。
- 验收命令与数字：
  ```
  for i in $(seq 20); do timeout 300 cargo test -q -p csvx-cli --test cli -- gate_ test-threads=8 || exit 1; done
  ```
  期望 **20/20 通过、0 失败**；若复现，报告必须带「第几次 / 测试名 / 原始错误」，并且修的是竞态而不是放宽断言。
- 风险：本机负载与 CI 不同，「20 次绿」不等于根除；结论写成「在 X 负载下 20/20」，不要写「已根除」。
- 顺序：3（低成本、止噪音）。

### 2.3 区 HP 视觉基线纳入 CI 路径（1 步）

- 用户可见价值：间接——视觉回归目前在 CI 上等于没有。
- 事实：`ci.yml` 无前端/视觉步骤；`macos.yml` 只在 `crates/**`、`Cargo.toml`、`Cargo.lock`、`scripts/gate.sh` 变更时触发；基线 `stamp = {chrome: Chrome/158.0.8127.37, platform: darwin}`，runner 上版本不同即 `skipping the comparison`（`check_visual_e2e.mjs:296-299`），且不落报告文件。
- 依赖：区 IM（`check_visual_gate.sh` 自带 serve/Chrome/陈旧包处理）+ 区 IN 的判词（已接线）。单独跑 `npm run test:visual` 需要先按 `scripts/check_visual_gate.sh` 的方式起 `csvx serve`（8811）与静态站（4173），或直接用该 gate 脚本跑。
- 涉及文件：`frontend/scripts/check_visual_e2e.mjs`（新增 `CSVX_VISUAL_REPORT` 落盘：stamp/build/ratio/verdict 每状态一条）、`.github/workflows/macos.yml`（固定 Chrome 版本 + `upload-artifact`）。按 TEAM 边界，workflow 文件归属 lead，QA 只交脚本侧。
- 拆解（25–40 分钟）：先只做「跑得完 + 有报告」，不做「跨平台像素比对」。
- 验收命令与数字：
  ```
  CSVX_VISUAL_REPORT=/tmp/vr.json timeout 240 npm run test:visual
  python3 -c "import json;d=json.load(open('/tmp/vr.json'));print(len(d['states']), d['stamp']['chrome'], d['verdicts'])"
  ```
  期望 `2` 个状态（`grid-with-cursor`、`frozen-divider`）+ `verdicts={'same':2,'suspect':0,'changed':0}`（或按实际漂移如实记录）；CI 上产出同名 artifact。
- 风险：跨平台字体/DPR 必然不同，**不要**在 CI 上重定 darwin 基线；CI 只负责「脚本不崩 + 有报告」。触发路径要加 `frontend/**`，否则前端改动不会触发。
- 顺序：4。

### 2.4 区 HS 证据历史纳入 gate 产物（1 步，归属需 lead 确认）

- 用户可见价值：间接——「每轮数字」是这套流程唯一的可信记录，目前它是本地产物。
- 事实：`docs/NIGHT_EVIDENCE.json` **已入库**（`git ls-files` 有），由 `scripts/write_night_checkpoint.py` 生成（自测 **19 PASS**），`scripts/check_night_checkpoint.py` 只校验「最后一条 round == progress 最新轮」（实测 `round=1578 open=8`，自测 **10 PASS**），没有单调性/可解释性判据；macOS CI 的触发路径不含 `docs/**`，所以 docs-only 的轮次在 CI 上根本不会跑。
- 依赖：区 HB/HC/HK（night-checkpoint 阶段、证据行、点名证据）都已交付。
- 涉及文件：`scripts/check_night_checkpoint.py`（+ 自测），`docs/NIGHT_EVIDENCE.json`（由生成器写，不手改）。按 TEAM 边界属 lead/基础设施，不派给四角色。
- 拆解：加三条判据——round 严格递增、条目上限 30、每条至少 1 条点名证据；`report`（无前导双横线） 打印 `history: N entries rounds 1→1578 单调 ok`。**不**在 CI 里重写历史（会造成并行冲突），只 fail 并给修复命令。
- 验收命令与数字：
  ```
  timeout 60 python3 scripts/check_night_checkpoint.py --self-test   # 10 → 14/14
  timeout 60 python3 scripts/check_night_checkpoint.py              # 打印 history: … 单调 ok
  timeout 120 cargo test -p csvx-cli --test docs                    # 25/25（文档不许编造 CLI 选项）
  ```
- 风险：CI 只验不改，历史仍由本地生成——写清楚「CI 负责发现停滞，不负责生成」，否则会误导。
- 顺序：5。

### 2.5 区 KL 分卷导出的打包 ZIP（3 步，先量后做）

- 用户可见价值：50 卷 = 50 次下载，合并成一个 ZIP 明显省事。
- 事实：`buildZip` 已存在（store-only，无依赖，`frontend/src/lib/zipexport.ts`），但只用于「视图包」（`ExportBundleDialog.tsx`，实测 **175,677 B / 3 文件 / 4038 行**）；分卷对话框在 `DataTable.tsx:3966`，后端 `/export` 支持 `start=`（`api.ts:629`）但没有整包 zip 接口；Rust 侧 `pack_zip` 已有（`crates/core/src/splitter.rs:256`）。
- 依赖：区 IZ（分卷导出）+ 区 IO（导出上限话术）。
- 拆解：

| 步 | 内容 | 负责人 | 文件范围 | 验收命令与数字 |
|---|---|---|---|---|
| KL-A | 量：50 卷总字节、单卷字节、浏览器端内存上限（store-only ZIP 需 ≈ 原始字节 + 少量头） | 后端 BE | 新增 `scripts/bench_export_parts.py`（只读 serve，不改进程） | 打印 `parts=50 total=NNN MB max_part=NN MB est_zip=NNN MB`；若 `est_zip > 400MB` 直接判「浏览器不可行」，转 KL-D |
| KL-B | 纯函数：`bundleParts(urls, fetchText)` 复用 `buildZip`，逐卷拼装、命名 `part-01.csv…` | 前端 FE | `frontend/src/lib/zipbundle.ts`（新增）、`frontend/tests/zipbundle.test.mjs` | `timeout 120 node --test tests/zipbundle.test.mjs` → **4/4**；`python3 -c "import zipfile;z=zipfile.ZipFile('/tmp/parts.zip');print(z.namelist())"` → 3 个条目 |
| KL-C | 入口 + E2E：分卷对话框加「打包成一个 ZIP」复选（默认关），3 卷夹具一次下载 | 测试 QA | `frontend/src/components/DataTable.tsx`（入口）、`frontend/scripts/check_exportparts_e2e.mjs`（新增） | E2E **12/12**；`downloads=1`、解包 `part-1..3`、总行数 = 网格 matched 行数（如 4038） |
| KL-D（备选） | 后端整包：`/export?start=0&parts=50&bundle=zip` 流式写盘（复用 `pack_zip`） | 后端 BE | `crates/cli/src/serve.rs` + serve 测试 | serve 新增 1 条 `bundle_zip_has_all_parts`；serve **204→205/205** |

- 风险：245MB 级 Blob 在浏览器里要占双份（Uint8Array + Blob），低内存机器可能崩；**不达标不强行上**（原验收句就允许这个结论）。
- 顺序：6（KL-B 可立刻做，KL-A 决定走 D 还是 C）。

## 3. 本轮建议派工（4 角色，文件范围不重叠）

> 前提：`git status` 显示 `visualjudge.mjs`、`scrollmap.ts`、`check_visual_e2e.mjs`（M）是**别人在途**的改动，本表不重复派、不回滚。

| 角色 | 一句话任务 | 只碰这些文件 | 验收（可复跑） |
|---|---|---|---|
| 前端 FE | **区 LW-B**：把已在途的 `scrollmap.ts` 接进 `DataTable`，让压缩域驱动滚动条高度与「scrollTop → 首行」，渲染仍按真实行高 | `frontend/src/components/DataTable.tsx`、复用 `frontend/src/lib/scrollmap.ts` | `timeout 300 npm test` 全绿（826+11）；`timeout 240 npm run test:jump` **32/32**；跳末行后第 5,000,000 行可见 |
| 后端 BE | **区 IX**：只对两个具名偶发测试连跑取证，复现才修端口/临时目录竞态，不许放宽断言 | `crates/cli/tests/cli.rs`（仅 `:22589`、`:22635` 两个测试） | `for i in $(seq 20); do timeout 300 cargo test -q -p csvx-cli --test cli -- gate_ test-threads=8 \|\| exit 1; done` → **20/20** |
| 测试 QA | **区 HP**：给视觉 E2E 加 `CSVX_VISUAL_REPORT` 落盘（stamp/build/ratio/verdict × 2 状态），**不**动基线、不改 `frontend/src/**` | `frontend/scripts/check_visual_e2e.mjs` | `CSVX_VISUAL_REPORT=/tmp/vr.json timeout 240 npm run test:visual` → `/tmp/vr.json` `states=2`、`verdicts same=2 suspect=0 changed=0` |
| 产品 PO | 本文件：关闭 3 项（GR/LF/IN）的证据、5 项拆解与验收数字；给 lead 一段可直接粘进 `progress.md` 的关闭标注 | `docs/ROADMAP_QUEUE.md` | 本文件第 1 节每条含「文件:行 + 测试名 + 数字」；第 3 节四个范围无交集 |

未派（留给下一轮）：区 HS（`scripts/` 顶层，TEAM 未派给四角色，需 lead 扩边界或自做）、区 KL-A/C（需先有 KL-A 的数字才能定方案）。

## 4. 验收口径（写死，不许改成「体验更好」）

- 前端单测：`timeout 300 npm test`，当前基线 **826/826**（+ 在途 `scrollmap` 11 / `visualjudge` 10 条，实际以 lead 合入后数字为准）。
- 大跳与首帧：`timeout 240 npm run test:jump`，当前 **32/32**，最差首帧 **35ms**（预算 300ms）。
- 后端文档口径：`timeout 120 cargo test -p csvx-cli --test docs`，**25/25**（仓库 .md 里以双横线开头的词会被当成 CLI 选项核对，写命令时别带前导双横线）。
- 视觉：`timeout 240 npm run test:visual`，阈值 `0.001`，两状态；干净重跑 0.00%，关掉光标环 0.38% → FAIL。
- 证据链：`timeout 60 python3 scripts/check_night_checkpoint.py` 必须打印 `round=<progress 最新轮> open=8`（本轮实测 `round=1578 open=8`）。
- 纪律：长命令一律 `timeout` 包裹（gate 2400s、单测 600s、探针 240s）；每轮最多一次 push；不跑全量 gate 的角色要写明「本轮未跑，风险=…」。

## 5. 下一轮候选（本轮不做，登记在此）

- 区 HP 的 CI 触发路径（`frontend/**`）+ 固定 Chrome 版本 + artifact，归 lead。
- 区 KL-D（后端整包 ZIP）视 KL-A 的量测结论决定是否启动。
- 区 LW 的备选方案 1（按行号锚定）只有在 LW-B 抖动超预算时才启用，不并行开工。
