# Session / Issue 交接约定

目标：**一 Issue → 一 Session**，减少注意力稀释。架构真相源仍是仓库根目录 [README.md](../README.md) 的「MES decode 架构（阶段一）」；Issue 只承载本切片队列与交接。

## 新 Session 开工清单

1. 打开本切片 GitHub Issue（见下表）。
2. 读 Issue 正文固定四节：**范围 / 不做 / 出门标准 / 交接**。
3. 再读 README 架构节（四项约束）；冲突时以 README 为准，并在 Issue 评论记下偏差。
4. 只做本 Issue；做完：`cargo test`、更新 Issue 勾选、必要时补「交接」节、再关 Issue 或开 PR。

## 阶段一 Issue 队列

| 切片 | Issue | 主题 | 依赖 |
|------|-------|------|------|
| Epic | [#1](https://github.com/hanrai/mescli/issues/1) | MES decode 阶段一总单 | — |
| A | [#2](https://github.com/hanrai/mescli/issues/2) | 骨架 + CLI `decode` | Epic |
| B | [#3](https://github.com/hanrai/mescli/issues/3) | `Calculate` 表达式机 | A |
| C | [#4](https://github.com/hanrai/mescli/issues/4) | 写槽 / 文本顶层 opcode | B |
| D | [#5](https://github.com/hanrai/mescli/issues/5) | 控制流 + `Target`（含未决） | A；完整文本需 B |
| E | [#6](https://github.com/hanrai/mescli/issues/6) | `PrepareSubCommands` + `GameCommand` | B |
| F | [#7](https://github.com/hanrai/mescli/issues/7) | 兼容回归 / 金标 | C–E 足够覆盖后 |
| G | [#8](https://github.com/hanrai/mescli/issues/8) | 分析层 filter / xref / focus / json | F 或译码稳定后 |

## Issue 正文模板（复制用）

```markdown
## 范围
- …

## 不做
- …

## 出门标准
- [ ] `cargo test` 通过
- [ ] …
- [ ] 未引入 README 禁止项（中部起跑、臆造 0x9/0xA resolve、完整语义模型）

## 交接
**状态：** not-started | in-progress | blocked | done
**读过：** README 架构节 / 相关 C++ 路径
**落点：** 主要改动文件
**未完成 / 坑：**
**下一步 Issue：**
```

## 文件 vs Issue

| 信息 | 放哪 |
|------|------|
| 架构边界、四项约束、验收矩阵 | `README.md` |
| 本切片范围与出门标准 | Issue 正文 |
| Session 进行中的坑、样本路径 | Issue「交接」或评论 |
| 跨 Session 仍长期有效的说明 | 本文件或 README（避免只活在聊天里） |
