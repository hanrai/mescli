# mescli

Nanpa2 离线 ARC/MES 工具（Rust，**无 Qt**）。给引擎开发提供伪指令/资源分析规格，不链接进游戏运行时。

## 姊妹仓库

| 仓库 | 路径 | 角色 |
|------|------|------|
| Nanpa2Rebirth | `../Nanpa2Rebirth` | Qt6 游戏引擎；32→64 位痛点在 FLAG / REG32 / 逻辑地址，不在 LZSS |
| elfExplorer | `../elfExplorer` | 旧 Qt MES 伪指令翻译器；**decode 语义蓝本** |
| mescli | `.` | 本仓库：干净 CLI |

工作区文件（可选）：`../Nanpa2-dev.code-workspace`（三根目录一起打开）。

## 设计共识

1. **冲突仲裁**：引擎与 explorer 对脚本解释不一致时，以**逆向 / 原版行为**为准，不以某一侧实现为绝对真理。
2. **移植策略**：mescli 先**忠实**对齐 `elfExplorer` 的 `MesDecoder` 输出（含已知怪癖），用注释标 `FIXME`；不要在学习/移植阶段偷偷“修正语义”。
3. **已知 explorer 注意点**（移植时保留并标注）：
   - opcode `0x8`（SetDim32）selector≠0：译成 `(char*)&mainStruct + reg32…`（偏移）
   - opcode `0xF5` selector≠0：译成 `((quint32*)reg32…)[i]`（更像裸指针）——与 `0x8` 不一致
   - `GetReg32` / `GetDim32` 的 `Readable` 前缀疑似对调
4. **引擎侧 REG32**：至少三处消费——`Calculate` 的 `0xF5`/`0xF6`、引擎 `0x14` 写槽、`SetDim32Bits`（opcode `8`）；存档整块 `FLAG` 会捎带槽字节。审计文档见引擎仓 `docs/audit/`。
5. **编码**：第一版非 ASCII 正文可用 `\xNN` 或原样字节；日后再加 Shift-JIS/GB。

## MES decode 架构（阶段一）

阶段一**有条件通过**的基线：忠实复现 explorer 译码状态机，结构化保存已确认事实，独立做兼容打印与分析；**不**建成完整游戏语义模型，**不**做 `Calculate` AST / 剧情语义 / 解释器执行。

### 三条边界

1. **译码**：还原原始指令及其状态转移（游标、`DecodeState`、变长字段、`Calculate`）。
2. **IR**：保存机器可读的指令事实；语义仍可能不完整，不宣称已恢复完整语义。
3. **Printer / Analysis**：对同一 IR 做不同解释；**筛选发生在完整译码之后**，不得为 `--from` / `--at` / `--focus` 让解码器从文件中部起跑（除非将来有状态检查点）。

```text
MES bytes
    → Stateful Decoder（游标 / DecodeState / Calculate）
    → DecodedMes { instructions, diagnostics }
        → print_explorer()   # 旧工具文本兼容
        → print_json()
        → filter_insns()
        → build_xrefs()
```

无法安全继续时译码必须 **失败**；`diagnostics` 可记录未知 opcode、未确认目标、兼容异常，但不能掩盖致命错误。若暂不需要多种诊断，`DecodedMes` 可先包装 `Vec<Insn>`。

### 四项约束

1. **`Span`**：`struct Span { start: u32, end: u32 }`，半开区间 `[start, end)`。
   - `--at POS`：`start <= POS && POS < end`
   - `--from/--to`：与指令 span **相交**即保留
   - 连续指令：`previous.end == next.start`
   - 阶段一只保留**文件内偏移**；不换算 `mesBuffer` / `0x1000` 等运行时地址（映射由独立逻辑处理）。

2. **`Target`**：区分原始操作数、解释后目标、未确认解释。示意：

   ```text
   Offset { raw: u32, resolved: Option<u32> }
   MesFile(String)
   Anchor { … }   # 字段以旧解码器与引擎为准
   ```

   不确定目标不得悄悄标成已确认绝对地址。目标优先放进 `InsnKind`（或统一 `targets()`），避免每条指令空 `Vec`。

3. **`explorer_text`**：仅用于与旧工具 **diff** 的兼容产物；**分析器禁止反向解析**。阶段二可让 Printer 主要靠结构化字段生成文本，旧文本降为测试基线。

4. **有状态译码**：实际形态接近 `decode_one(cursor: &mut Cursor, state: &mut DecodeState) -> Result<Insn>`，不是无上下文的 `decode_one(bytes) -> Insn`。`DecodeState` 只保存**译码**所需状态，≠ 游戏运行时。成功必须推进游标；失败带位置与原因；禁止未知指令上零进度死循环。

### IR 形态（最小、可扩展）

按 `mesdecoder.cpp` 已识别 opcode 增量扩展，不预建完整语义模型。文档级示意（非最终类型）：

```rust
struct Insn {
    span: Span,
    opcode: u8,
    kind: InsnKind,        // Jump / CallMes / WriteReg32 / Text / Other …
    explorer_text: String, // 仅兼容
}
```

`Jump` 等变体应在类型上强制带目标；多目标指令再用集合。具体操作数宽度与含义以旧解码器 / 引擎证据为准。

### 显式未决（不得固化为已确认 IR 规则）

- opcode `0x9` / `0xA`：操作数是文件内绝对偏移还是需相对 `mesBuffer` 基址换算——待源码 / 运行时核对。
- opcode `0x12` 锚点与运行时 cursor 的对应关系——同上。

## CLI

```text
mescli list     <arc> [--filter GLOB]
mescli extract  <arc> <name> [-o FILE|-] [--raw] [--compat-old]
mescli compress <file|-> [-o FILE|-] [--compat-old]
mescli decode   <arc> <name.mes> [-o FILE] [decode-opts…]
mescli decode   <file.mes> [-o FILE] [decode-opts…]
mescli batch    <arc> [-o DIR] [--only '*.MES']             # 未实现
```

骨架已实现：`0x0` / `0x11` / 其余 `UnknownCommand_<decimal>` + `print_explorer`。`decode-opts` 均**未实现**（规划，均在完整 `decode_insns` 之后过滤）：

| 参数 | 定义 |
|------|------|
| `--at POS` | 返回包含该**文件内**偏移的指令 |
| `--from/--to` | 指令 span 与给定范围相交则保留 |
| `--xref POS` | 搜索**已确认**指向该文件内偏移的引用 |
| `--jumps` | 仅控制流转移（≠ 所有引用；跨脚本调用 / 锚点另论） |
| `--focus reg32` | 仅已结构化识别的读写；**不是**完整寄存器使用分析（无 Calculate AST 时须如实说明） |
| `--format text\|json` | `text`=explorer 对齐；`json` 带版本标识的稳定结构 |

`extract` / `compress`：默认写 **stdout**；`-o FILE` 写文件；`-` 表示 stdin/stdout。`extract --raw` 跳过解压。明文/解压结果超过 **1MiB** 时 stderr 警告（旧引擎固定缓冲风险）；`--compat-old` 则因此失败。1MiB **不是**编解码硬上限。`compress` 为贪心编码，只保证 round-trip，不与原版 ARC 字节一致。

退出码：成功 `0`；找不到文件/条目 `1`；格式/译码/compat 强制失败 `2`。

## 实现分期

1. **MVP**（已完成）：`list` / `extract` / `compress` + ARC 目录 + LZSS
2. **decode 骨架**：`decode_insns` + 最小 `Insn` / `DecodedMes` + `print_explorer`；少量 opcode + `UnknownCommand_XX`，跑通流水线
3. **对齐 explorer**：按 `mesdecoder.cpp` 增量补全；按下表验收（文本 diff 为兼容基线，非唯一正确性证明）
4. **分析层**（IR 之上）：`filter_insns` / `build_xrefs` / `--focus` / `--format json`；不回改译码状态机

### 阶段一验收矩阵

| 验收项目 | 目的 |
|----------|------|
| 原版文本逐字节 diff | 防止输出行为回归（兼容 ≠ 语义正确） |
| 指令 `span` 单调、合法、无意外重叠 | 检查游标与边界 |
| opcode、目标操作数与原始字节一致 | 检查结构化提取 |
| 已确认的跳转目标可解析 | 检查 xref |
| 截断、非法 opcode、畸形数据 | 检查错误处理 |
| `decode` / `--focus` / `--xref` 不改变 IR | 保证分析与译码解耦 |

测试预期分两套：**旧工具兼容** vs **经原版引擎或人工逆向确认的格式事实**。冲突时才有依据决定是否保留 `FIXME`。

## 模块

```text
src/
  main.rs      # clap
  arc.rs       # 目录表、按名查找、读区间
  lzss.rs      # DecodeArcMes 语义 + 贪心 encode
  mes/         # 译码 + IR + printer（analysis 未加）
```

参考实现：

- LZSS：`../elfExplorer/DecodeArcMes.cpp`
- ARC XOR / 读条目：`../elfExplorer/filemanager.cpp`（`decodeFilenames`）
- 伪指令：`../elfExplorer/mesdecoder.cpp`

## 依赖原则

尽量少：`clap`；错误用 `anyhow`（CLI）或 `thiserror`（库）。暂不引入 async。

## 给后续 Agent / 新 Session 的提示

**工作方式：** 一 [Issue](https://github.com/hanrai/mescli/issues/1) 一 Session；交接约定见 [`docs/SESSION_HANDOFF.md`](docs/SESSION_HANDOFF.md)。先打开本切片 Issue 的「范围 / 不做 / 出门标准 / 交接」，再读本 README 架构节。

下一刀默认：[**#3 decode B Calculate**](https://github.com/hanrai/mescli/issues/3)。有状态机忠实对齐 explorer，产出 `DecodedMes`；`print_explorer` 做兼容 diff；分析只滤 IR，不从文件中部起跑。不要把 IR 做成完整游戏语义模型；`0x9`/`0xA`/`0x12` 未决项不得臆造。不要改 Nanpa2Rebirth 除非用户明确要求。
