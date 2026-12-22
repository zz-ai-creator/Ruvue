# 山海列车

在 VS Code 中打开 App.rv，运行 Ruvue: Open Design Preview to the Side。
需要 Ruvue 插件 0.3.0 或更高版本。预览无需启动 CLI 或 Ruvis。

- App.rv 通过 heading 具名插槽传入日期，通过默认插槽传入座位信息。
- components/Ticket.rv 负责票面和插槽，内嵌 Route.rv。
- components/Route.rv 展示车站、时间和 Track.rv。
- components/Track.rv 负责轨道。试着把 .line 的背景改为 #238c84，查看父级预览。

仅使用静态导入、模板和样式。车次和时间均为示例数据。
