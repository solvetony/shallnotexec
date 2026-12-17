#!/usr/bin/env node
const { inspect } = require('../security-core')
inspect(process.argv[2] || '.').then(result => {
  console.log(JSON.stringify(result, null, 2))
  process.exitCode = result.unknown.length ? 2 : Number(result.findings.length > 0)
}).catch(error => {
  console.error(error.message)
  process.exitCode = 2
})
