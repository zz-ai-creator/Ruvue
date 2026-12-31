# 原生离线验收

从仓库根目录执行，传入同一工作树构建的 CLI。

~~~powershell
python tools/offline-shell.py target/debug/ruvue.exe --inventory
~~~

[场景清单](../../tools/offline-cases.json)列出 82 组输入与断言，共 995 步。验收程序检查重复入口、场景总数与步数。保留 target/offline 下的执行记录，定位失败时使用相同的入口及场景文件单独重放。

CSS 批量宿主的准备、状态隔离与浏览器参考见[批量验收](../../tools/css-compat/batch/README.md)。
