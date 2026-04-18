# oxc-svgr

基于 [Oxc](https://oxc.rs) 工具链的 CLI：把 SVG 转换为符合 React 规范的组件代码（功能对齐 `@svgr/cli` 的常用能力，并提供模板/属性映射/样式处理等扩展点）。

## 安装/运行

本仓库当前以 Rust 二进制形式提供：

```bash
cargo run -- --help
```

编译为二进制（可执行文件）：

```bash
cargo build --release
# macOS/Linux: ./target/release/oxc-svgr
```

## 用法

单文件输出到 stdout：

```bash
cargo run -- path/to/icon.svg > Icon.jsx
```

目录批量输出（递归扫描 `**/*.svg`）：

```bash
cargo run -- assets/icons --out-dir src/icons
```

TypeScript：

```bash
cargo run -- --typescript assets/icons --out-dir src/icons
```

stdin（配合管道）：

```bash
cat icon.svg | cargo run -- - > Icon.jsx
cat icon.svg | cargo run -- - --stdin-filename Icon.svg > Icon.jsx
```

## 常用选项

- `--out-dir <DIR>`：输出目录（多个输入/目录输入时必填）
- `--typescript`：生成 TSX（并使用 `SVGProps<SVGSVGElement>` 作为 props 类型）
- `--icon`：将根 `svg` 的 `width/height` 设置为 `1em`
- `--expand-props <start|end|none>`：控制 `{...props}` 在根 `svg` 的位置（默认 `end`）
- `--ref`：使用 `forwardRef`，并注入 `ref={ref}` 到根 `svg`
- `--memo`：默认导出时包裹 `React.memo`
- `--export-type <default|named>` / `--named-export <NAME>`：控制导出方式
- `--style <string|object>`：`style` 属性处理策略（默认 `string`；`object` 会把 `style="a:b;c:d"` 转成 `style={{ a: "b", c: "d" }}`）
- `--remove-style-element`：移除 `<style>` 元素节点
- `--svg-props K=V`：给根 `svg` 增补/覆盖属性（可重复）
- `--attr-map K=V`：自定义属性名映射（可重复）
- `--replace-attr-values FROM=TO`：属性值替换（精确匹配，可重复）
- `--config <FILE>`：加载 JSON/YAML/TOML 配置
- `--template <FILE>`：使用自定义 handlebars 模板
- `--no-prettier`：关闭基于 oxc 的“解析 + codegen”输出规整（仍保证语法正确）
- `--ext <EXT>`：强制输出扩展名（默认：JSX→`jsx`，TSX→`tsx`）
- `--export-type <default|named>`：导出方式
- `--named-export <NAME>`：named export 时导出的名字
- `--stdin-filename <NAME>`：stdin 模式（输入为 `-`）时用于推导组件名（默认 `SvgComponent.svg`）

## 配置文件

支持 JSON / YAML / TOML。字段采用 `kebab-case`。

### 配置字段

- `inputs`：输入路径列表（文件或目录）。当 CLI 没有传入 INPUT 时会使用该字段（用于“一键批量转换”）
- `out-dir`：输出目录。当 CLI 没有传入 `--out-dir` 时会使用该字段
- `include`：目录扫描的 glob 列表（默认：`["**/*.svg","**/*.SVG"]`）
- `typescript`：bool
- `icon`：bool
- `expand-props`：`start | end | none`
- `ref`：bool
- `memo`：bool
- `export-type`：`default | named`
- `named-export`：string | null
- `style`：`string | object`
- `remove-style-element`：bool
- `prettier`：bool
- `template`：模板文件路径（相对路径以配置文件所在目录为基准解析）
- `ext`：输出扩展名（例如 `tsx`/`jsx`/`ts`/`js`）
- `svg-props`：map（仅对根 `svg` 生效，覆盖同名属性）
- `attr-map`：map（属性名映射）
- `replace-attr-values`：map（属性值替换，精确匹配）

### 示例（YAML）

```yaml
inputs:
  - ./assets/icons
out-dir: ./src/icons
include:
  - "**/*.svg"

typescript: true
icon: false
expand-props: none
ref: false
memo: false
export-type: default
named-export: null
style: string
remove-style-element: false
prettier: true
template: ../templates/mui-svgicon.hbs
ext: tsx

svg-props:
  focusable: "false"
  aria-hidden: "true"

attr-map:
  fill-rule: fillRule
  clip-rule: clipRule

replace-attr-values:
  "#000": currentColor
  ".08": "{0.08}"
```

### 示例（TOML）

```toml
typescript = true
icon = true
expand-props = "end"
ref = false
memo = false
export-type = "default"
style = "string"
remove-style-element = false
prettier = true

[svg-props]
focusable = "false"
aria-hidden = "true"

[attr-map]
"fill-rule" = "fillRule"

[replace-attr-values]
"#000" = "currentColor"
```

## 自定义模板（handlebars）

`--template` 指定模板文件后，会用 handlebars 渲染。当前内置并传入的变量：

- `componentName`：组件名（由输入文件名推导）
- `jsx`：转换后的 JSX 片段（注意用 `{{{jsx}}}` 以避免转义）
- `jsxChildren`：根 `svg` 的 children JSX 片段（常用于自定义包装组件，例如 MUI `SvgIcon`）
- `exportStmt`：导出语句字符串
- `svgViewBox`：根 `svg` 的 `viewBox`（缺省为空字符串）
- `svgWidth` / `svgHeight`：根 `svg` 的 `width/height`（缺省为空字符串）
- `svgWidthNumber` / `svgHeightNumber`：当 `width/height` 可解析为数字时提供（否则为 null）
- `typescript`：是否 TSX
- `memo`：是否启用 memo
- `ref`：是否启用 forwardRef

### 模板如何开发

- 模板是 handlebars 文本文件，扩展名不受限制（`.hbs/.tsx/.txt` 都可以）
- 输出 JSX/TSX 时，包含 JSX 片段的变量需要用三重大括号避免转义：`{{{jsx}}}` / `{{{jsxChildren}}}`
- 如果模板里本身要写 JSX 的双花括号（例如 `sx={{...}}`），需要避免出现连续的 `{{`，否则会被 handlebars 当作语法：
  - 例如写成 `sx={ { width: 86, height: 64 } }`（中间插入空格）

最小模板示例：

```hbs
import * as React from "react";

const {{componentName}} = (props) => (
{{{jsx}}}
);

{{{exportStmt}}}
```

### MUI SvgIcon 模板示例

参考仓库内置模板 [mui-svgicon.hbs](file:///Users/dongzhuo/Desktop/work/02_personal/ACT_active/oxc-svgr/templates/mui-svgicon.hbs)。

## 配置 + 模板 的使用方式

使用 YAML 配置文件：

```bash
./target/release/oxc-svgr --config path/to/config.yaml path/to/icon.svg
```

一键批量（只用配置文件，不传 INPUT / --out-dir）：

```bash
./target/release/oxc-svgr --config path/to/config.yaml
```

使用配置里的 `template`：

- 配置文件里写 `template: ../templates/mui-svgicon.hbs`
- CLI 直接 `--config xxx.yaml` 即可

CLI 覆盖配置（例如临时换模板）：

```bash
./target/release/oxc-svgr --config path/to/config.yaml --template path/to/other.hbs path/to/icon.svg
```
