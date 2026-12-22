const vscode = require('vscode')
const fs = require('node:fs')
const path = require('node:path')

exports.run = async () => {
  const dir = process.env.RUVUE_VISUAL_SESSION
  let current
  for (let i = 0; i < 900; i++) {
    const name = fs.readFileSync(path.join(dir, 'request'), 'utf8').trim()
    if (name === 'done') return
    if (name !== current && ['App', 'Css', 'Matrix', 'Corners', 'Corners72', 'Corners96', 'Corners112', 'CornersExtra72', 'CornersExtra96', 'CornersExtra112'].includes(name)) {
      const file = path.resolve(__dirname, '../examples/browser-defaults', name + '.rv')
      const doc = await vscode.workspace.openTextDocument(file)
      await vscode.window.showTextDocument(doc, vscode.ViewColumn.One)
      await vscode.commands.executeCommand('ruvue.openPreview')
      current = name
      fs.writeFileSync(path.join(dir, 'ready'), name + ' ' + vscode.version)
    }
    await new Promise(resolve => setTimeout(resolve, 200))
  }
  throw new Error('Webview comparison timed out')
}
