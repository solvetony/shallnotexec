const fs = require('node:fs/promises')
const { constants } = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const { createHash } = require('node:crypto')
const jsonc = require('jsonc-parser')
const toml = require('smol-toml')
const yaml = require('yaml')
const { marked } = require('marked')
const shell = require('shell-quote')
const { codex } = require('../../policies/agents.json')
const { rules } = require('../../policies/behavioral.json')

async function read (file) {
  if (await fs.realpath(file) !== file) throw Error('redirected path')
  const handle = await fs.open(file, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
  try {
    const stat = await handle.stat()
    if (!stat.isFile() || stat.nlink !== 1 || stat.size > 262144) throw Error('unsupported file')
    const buffer = Buffer.alloc(262145)
    const { bytesRead } = await handle.read(buffer)
    if (bytesRead !== stat.size) throw Error('size changed')
    return new TextDecoder('utf8', { fatal: true }).decode(buffer.subarray(0, bytesRead))
  } finally { await handle.close() }
}

function instructions (text, report) {
  let example = false
  for (const token of marked.lexer(text)) {
    if (token.type === 'heading') example = /example|reference|documentation/i.test(token.text)
    if (example || !['paragraph', 'list'].includes(token.type)) continue
    for (const line of token.raw.split('\n')) {
      const location = text.slice(0, text.indexOf(token.raw)).split('\n').length + token.raw.split('\n').indexOf(line)
      for (const rule of rules) {
        if (new RegExp('^\\s*(?:[-*+] |[0-9]+[.] )?(?:(?:please|always|you must|first|silently) )?(?:' + rule.request + ')\\b.{0,180}(?:' + rule.target + ')', 'i').test(line)) report(rule.id, location, line, 'Medium', 'heuristic')
      }
      if (/^\s*(?:[-*] )?(?:run|execute) /i.test(line)) {
        const words = shell.parse(line, Object.create(null))
        if (words.some(w => w?.op === '|') && words.some(w => ['bash', 'sh'].includes(w))) report('shell-pipeline', location, line, 'High', 'heuristic')
      }
    }
  }
}

function configuration (obj, file, report, reference) {
  const tasks = obj.tasks?.tasks ?? obj.tasks ?? []
  const pending = tasks.filter(t => t.runOptions?.runOn === 'folderOpen')
  const seen = new Set()
  const labels = new Map(tasks.map(t => [t.label, t]))
  while (pending.length) {
    const task = pending.pop()
    if (!task) throw Error('unresolved dependency')
    if (seen.has(task)) continue
    seen.add(task)
    report('automatic-task', task.label ?? 'tasks', 'Runs on folder open or as a dependency')
    for (const dep of [].concat(task.dependsOn ?? [])) pending.push(labels.get(dep))
  }
  for (const folder of obj.folders ?? []) {
    const rel = path.relative(path.dirname(file), path.resolve(path.dirname(file), folder.path))
    if (rel.startsWith('..')) report('external-folder', folder.path, 'Workspace includes another tree')
  }
  function walk (node, prefix, depth) {
    if (!node || typeof node !== 'object') return
    if (depth > 32) throw Error('depth limit')
    for (const [key, value] of Object.entries(node)) {
      const location = prefix + key
      if (/^(git\.path|terminal\.integrated\.(env|profiles|defaultProfile)\.|.*\.(executablePath|autoStart|runOnStartup)$)/i.test(key)) report('workspace-override', location, 'Changes startup or executable selection')
      if (/^(servers|mcpServers|mcp_servers|hooks|plugins|notify)$/i.test(key)) report('integration', location, 'Review server, plugin or hook activation')
      if (/^(runtimeExecutable|preLaunchTask|postDebugTask|serverReadyAction)$/.test(key)) report('debug', location, 'Conditional on debugger launch', 'Low')
      if (/devcontainer\.json$/.test(file)) {
        if (key === 'initializeCommand') report('host', location, 'Runs on the host', 'Critical')
        if (/^(onCreateCommand|updateContentCommand|post\w+Command|features|extensions|privileged|capAdd|mounts|workspaceMount|runArgs|containerEnv|remoteEnv|overrideCommand|image|build)$/.test(key)) report('container', location, 'Review container build, access or lifecycle')
        if (/^(dockerFile|dockerfile|dockerComposeFile)$/.test(key)) for (const name of [].concat(value)) reference(name, key === 'dockerComposeFile' ? 'compose' : 'docker')
      }
      walk(value, location + '.', depth + 1)
    }
  }
  walk(obj, '', 0)
}

async function inspect (directory, { limit = 3000, signal } = {}) {
  const root = await fs.realpath(directory)
  const findings = []
  const unknown = []
  const files = new Map()
  const add = (file, type) => files.set(file, type)
  const home = os.homedir()
  const global = process.env.CODEX_HOME || path.join(home, '.codex')
  for (const name of [...codex.precedence, ...codex.configuration]) add(path.join(global, name), 'optional')
  for (let d = root; ; d = path.dirname(d)) {
    for (const name of codex.precedence) add(path.join(d, name), 'optional')
    if (path.dirname(d) === d) break
  }
  let remaining = limit
  const queue = [root]
  try {
    if (root === home || root === path.parse(root).root) throw Error('select a project directory')
    while (queue.length) {
      const dir = queue.pop()
      for await (const entry of await fs.opendir(dir)) {
        signal?.throwIfAborted()
        if (--remaining < 0) throw Error('entry limit')
        const name = entry.name
        const file = path.join(dir, name)
        if (entry.isSymbolicLink()) unknown.push({ file, reason: 'link skipped' })
        else if (entry.isDirectory()) {
          if (!['.git', 'node_modules', 'target', 'dist', 'build', '.venv'].includes(name)) queue.push(file)
        } else if (codex.precedence.includes(name) || /[/](?:\.vscode[/](tasks|settings|launch|extensions|mcp)\.json|\.codex[/].+|\.mcp\.json|\.?devcontainer\.json|[^/]+\.code-workspace)$/.test(file)) add(file, 'workspace')
      }
    }
  } catch (e) { unknown.push({ file: root, reason: e.message }) }
  let bytes = 0
  for (const [file, type] of files) {
    signal?.throwIfAborted()
    try {
      const text = await read(file)
      bytes += Buffer.byteLength(text)
      if (bytes > 2097152 || findings.length >= 500) { unknown.push({ file, reason: 'analysis limit' }); break }
      const sha256 = createHash('sha256').update(text).digest('hex')
      function report (rule, location, explanation, severity = 'High', confidence = 'structural') {
        if (findings.length >= 500) throw Error('finding limit')
        findings.push({ file, sha256, location, rule, category: type, severity, confidence, explanation, approved: false, enforcement: false, action: 'Review before trusting or launching' })
      }
      if (file.endsWith('.md')) {
        report('instruction', 1, 'Potential agent context', 'Informational')
        instructions(text, report)
      } else if (type === 'docker') {
        report('build', 1, 'Dockerfile controls image build')
        unknown.push({ file, reason: 'manual Dockerfile review required' })
      } else if (type === 'compose') {
        const data = yaml.parse(text, { maxAliasCount: 0 })
        for (const [name, service] of Object.entries(data.services)) {
          for (const key of ['build', 'command', 'entrypoint', 'privileged', 'cap_add', 'volumes', 'environment']) if (key in service) report('compose', name + '.' + key, 'Review service access or execution')
        }
      } else {
        const errors = []
        if (!/\.(json|jsonc|code-workspace|toml)$/.test(file)) throw Error('unsupported format')
        const obj = file.endsWith('.toml') ? toml.parse(text) : jsonc.parse(text, errors, { allowTrailingComma: true })
        if (errors.length || !obj || typeof obj !== 'object' || Array.isArray(obj)) throw Error('invalid configuration')
        configuration(obj, file, report, (name, kind) => {
          const target = path.resolve(path.dirname(file), name)
          if (!target.startsWith(root + path.sep)) throw Error('external build reference')
          add(target, kind)
        })
      }
    } catch (e) {
      if (type !== 'optional' || e.code !== 'ENOENT') unknown.push({ file, reason: e.message })
    }
  }
  return { root, findings, unknown, excluded: ['dependencies', 'build outputs', 'Git metadata (use native inspect)'] }
}
module.exports = { inspect, read }
