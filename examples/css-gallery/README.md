# CSS Gallery · 六库样式展示

每个文件都是可单独启动的原生示例。用 Tab 观察键盘焦点，用鼠标查看按钮悬停和按下状态。按钮不执行业务操作。展示区、标题及控件通过 exhibit.css 显式指定 Arial，其他组件样式使用原库。每个页面只导入一个库。

[六库对照表与截图](../../docs/compatibility/libraries.zh-CN.md)汇总同一轮 GitHub CI 的默认、首次 Tab 和稳定帧数据。[原始 JSON](../../docs/media/css-gallery.json)保留每个展示行的局部误差。

| 页面 | 对照内容 |
| --- | --- |
| [Tailwind CSS](Tailwind.rv) | 工具类、圆角、禁用透明度、状态标签 |
| [daisyUI](Daisy.rv) | 浅色主题按钮、语义变体和徽章 |
| [Bulma](Bulma.rv) | 按钮、状态色和标签 |
| [Bootstrap](Bootstrap.rv) | 按钮和徽章 |
| [Pico CSS](Pico.rv) | 原生按钮、轮廓和对比色 |
| [Pure.css](Pure.rv) | 按钮、禁用和按钮组 |

## 准备并运行

从仓库根目录执行。使用仓库锁定的依赖版本。Windows 可给可执行文件追加 .exe。

```sh
cargo build --locked -p ruvue-cli
cd tools/css-compat
npm ci
npx --no-install @tailwindcss/cli -i gallery.css -o output-gallery.css --minify
cd ../..
python examples/css-gallery/gallery.py
target/debug/ruvue run examples/css-gallery/Daisy.rv
```

gallery.py 在复制前检查 SHA-256。Tailwind 使用官方 CLI 单独扫描 Tailwind.rv，修改工具类后需重新构建并核对哈希。其他五库直接使用[兼容测试集](../../tools/css-compat/README.md)锁定的发布文件。vendor 和 results 为本地生成目录。

## Chrome 对照

```sh
python -m pip install -r tools/visual-requirements.txt
python -m playwright install chromium
python examples/css-gallery/gallery.py --cli target/debug/ruvue
```

可用 `--browser` 指定已安装的 Chrome 可执行文件。浏览器保留模板标签、类名和样式顺序，只提供文档外壳、body 零边距和 window 块级容器。

[场景](smoke.json)在原生端依次截图、按 Tab、截图、推进 1 秒并再次截图。浏览器截图会完成有限过渡，原生即时帧和稳定帧共用同一张浏览器焦点参考图。

- `results/comparison.png` 从左到右为浏览器、Ruvue、绝对差异，展示 12 个默认及即时焦点对照。
- `results/summary.json` 的 `mae` 记录整帧误差，焦点记录中的 `settled_mae` 补充 6 个稳定帧误差。任一整帧超过 1.5，命令返回非零。
- `row_mae` 按浏览器原坐标比较各行，可用于检查按钮组排列、轮廓和焦点。每个库的子目录保留原始截图、差值图和原生日志。

更新文档样本时，从同一份桌面验收产物取出 `comparison.png` 与 `summary.json`，同步替换 `docs/media/css-gallery.png` 和 `docs/media/css-gallery.json`，并更新中英文对照表的来源及数值。

[独立视觉套件](../../tools/css-compat/visual-cases.json)另有 69 个对照用例，覆盖字体、继承、布局、输入和交互状态。
