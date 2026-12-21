const { cssProbeAt, describe } = require('./css-contract.cjs')
const vscode = require('vscode')
const path = require('node:path')
const fs = require('node:fs/promises')
const { previewTree } = require('./preview.cjs')

function inside(root, file) {
  const relative = path.relative(root, file)
  return !path.isAbsolute(relative) && relative !== '..' && !relative.startsWith('..' + path.sep)
}

function activate(context) {
  context.subscriptions.push(vscode.languages.registerHoverProvider('ruvue', {
    provideHover(document, position) {
      const row = cssProbeAt(document.getText(), document.offsetAt(position))
      if (row) return new vscode.Hover(new vscode.MarkdownString().appendText(describe(row)))
    }
  }))
  const panels = new Map()
  context.subscriptions.push(vscode.commands.registerCommand('ruvue.openPreview', () => {
    const doc = vscode.window.activeTextEditor?.document
    if (doc?.languageId !== 'ruvue') return
    const key = doc.uri.toString()
    if (panels.has(key)) return panels.get(key).reveal(vscode.ViewColumn.Beside, true)

    const local = doc.uri.scheme === 'file'
    const folder = path.dirname(doc.fileName)
    const root = vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath || folder
    const assets = vscode.Uri.joinPath(context.extensionUri, 'assets')
    const panel = vscode.window.createWebviewPanel('ruvue.design', 'Ruvue · ' + path.basename(doc.fileName),
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      { enableScripts: false, enableForms: false, localResourceRoots: local ? [vscode.Uri.file(root), assets] : [] })
    panels.set(key, panel)
    const view = panel.webview
    function imageUri(src, file) {
      if (!local || !/^[\w .\-/]+\.(?:png|jpe?g|webp|gif|avif)$/i.test(src) ||
          src.startsWith('/') || src.split('/').includes('..')) return ''
      return view.asWebviewUri(vscode.Uri.file(path.resolve(path.dirname(file), src))).toString()
    }

    function resolve(file, src) {
      if (!local || /[\\:\0]/.test(src)) return
      const dir = path.dirname(file)
      const parts = dir.split(path.sep)
      const index = parts.lastIndexOf('src')
      const base = index < 0 ? path.join(root, 'src') : parts.slice(0, index + 1).join(path.sep)
      const id = src.startsWith('@/') ? path.resolve(base, src.slice(2)) : path.resolve(dir, src)
      if (inside(root, id)) return id
    }

    let last, timer
    let revision = 0
    let files = new Set([doc.fileName])
    const open = id => vscode.workspace.textDocuments.find(d => d.fileName === id)
    async function refresh(version) {
      const dependencies = new Set([doc.fileName])
      async function read(id) {
        if (version !== revision) return
        dependencies.add(id)
        files.add(id)
        try {
          const real = await fs.realpath(id)
          if (!inside(await fs.realpath(root), real)) return
          const current = open(id)
          if (current) return current.getText()
          const stat = await fs.stat(real)
          if (stat.isFile() && stat.size <= 2000000) return await fs.readFile(real, 'utf8')
        } catch { /* Missing CSS is reported by previewTree. */ }
      }
      const html = await previewTree((open(doc.fileName) || doc).getText(), doc.fileName,
        resolve, read, imageUri, local ? view.cspSource : "'none'",
        local ? view.asWebviewUri(vscode.Uri.joinPath(assets, 'focus-ring.svg')).toString() : '')
      if (version !== revision) return
      files = dependencies
      if (!html && last) return
      const next = html || '<p>Add a &lt;template&gt; block to preview this component.</p>'
      if (next !== last) view.html = last = next
    }
    function schedule(uri) {
      if (!files.has(uri.fsPath) && uri.toString() !== key) return
      clearTimeout(timer)
      const version = ++revision
      timer = setTimeout(() => refresh(version), 150)
    }
    const changes = vscode.workspace.onDidChangeTextDocument(({ document, contentChanges }) => {
      if (contentChanges.length) schedule(document.uri)
    })
    const closed = vscode.workspace.onDidCloseTextDocument(document => schedule(document.uri))
    const watcher = local && vscode.workspace.createFileSystemWatcher(
      new vscode.RelativePattern(root, '**/*.{rv,ruvue,vue,css}'))
    if (watcher) {
      watcher.onDidChange(schedule)
      watcher.onDidCreate(schedule)
      watcher.onDidDelete(schedule)
    }
    panel.onDidDispose(() => {
      revision++
      clearTimeout(timer)
      changes.dispose()
      closed.dispose()
      if (watcher) watcher.dispose()
      panels.delete(key)
    })
    return refresh(revision)
  }), { dispose: () => { for (const panel of panels.values()) panel.dispose() } })
}

module.exports = { activate }
