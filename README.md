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

## CLI

```text
mescli list     <arc> [--filter GLOB]
mescli extract  <arc> <name> [-o FILE|-] [--raw] [--compat-old]
mescli compress <file|-> [-o FILE|-] [--compat-old]
mescli decode   <arc> <name.mes> [-o FILE]     # 未实现
mescli decode   <file.mes> [-o FILE]           # 未实现
mescli batch    <arc> [-o DIR] [--only '*.MES'] # 未实现
```

`extract` / `compress`：默认写 **stdout**；`-o FILE` 写文件；`-` 表示 stdin/stdout。`extract --raw` 跳过解压。明文/解压结果超过 **1MiB** 时 stderr 警告（旧引擎固定缓冲风险）；`--compat-old` 则因此失败。1MiB **不是**编解码硬上限。`compress` 为贪心编码，只保证 round-trip，不与原版 ARC 字节一致。

退出码：成功 `0`；找不到文件/条目 `1`；格式/译码/compat 强制失败 `2`。

## 实现分期

1. **MVP**（已完成）：`list` / `extract` / `compress` + ARC 目录 + LZSS
2. **decode 骨架**：少量 opcode + `UnknownCommand_XX`，跑通流水线
3. **对齐 explorer**：按 `mesdecoder.cpp` 增量补全；输出与旧工具 **diff** 做回归
4. **审计增强**（可选）：`--focus reg32` 或导出 `reg32-usage.json`

## 模块

```text
src/
  main.rs      # clap
  arc.rs       # 目录表、按名查找、读区间
  lzss.rs      # DecodeArcMes 语义 + 贪心 encode
  mes/         # 译码（可后加）
```

参考实现：

- LZSS：`../elfExplorer/DecodeArcMes.cpp`
- ARC XOR / 读条目：`../elfExplorer/filemanager.cpp`（`decodeFilenames`）
- 伪指令：`../elfExplorer/mesdecoder.cpp`

## 依赖原则

尽量少：`clap`；错误用 `anyhow`（CLI）或 `thiserror`（库）。暂不引入 async。

## 给后续 Agent / 新 Session 的提示

读完本 README 即可开工。下一刀：**MES `decode` 骨架**，语义对齐 elfExplorer，不要改 Nanpa2Rebirth 除非用户明确要求。
