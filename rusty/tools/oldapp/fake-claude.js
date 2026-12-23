#!/usr/bin/env node
// Stand-in for the Claude Code CLI, only for the reference screenshots (shots.js installs it as ~/.local/bin/claude in the
// isolated home). It never talks to the network. Chat: the stream-json protocol Cortex uses; terminal: a static screen.
'use strict';
const args = process.argv.slice(2), out = o => process.stdout.write(JSON.stringify(o) + '\n'), sleep = ms => new Promise(r => setTimeout(r, ms));
if (args.includes('-p')) {
  let buf = '', n = 0; const wait = new Map();
  const say = async (id, text) => {
    out({type:'stream_event', event:{type:'message_start', message:{id}}});
    out({type:'stream_event', event:{type:'content_block_start', content_block:{type:'text'}}});
    for (const p of text.match(/[\s\S]{1,40}/g)) { out({type:'stream_event', event:{type:'content_block_delta', delta:{type:'text_delta', text:p}}}); await sleep(5); }
    out({type:'stream_event', event:{type:'content_block_stop'}});
    out({type:'assistant', message:{id, content:[{type:'text', text}], usage:{input_tokens:1200, cache_read_input_tokens:10400, output_tokens:240}}});
  };
  const ask = (tool_name, input, more = {}) => new Promise(r => { const request_id = 'req' + (++n); wait.set(request_id, r); out({type:'control_request', request_id, request:{subtype:'can_use_tool', tool_name, input, ...more}}); });
  async function turn(text){
    out({type:'system', subtype:'init', session_id:'0a0a0a0a-0000-4000-8000-000000000009'});
    if (/question/i.test(text)) {
      await ask('AskUserQuestion', {questions:[{header:'Table style', question:'Which table style should I use?', options:[{label:'booktabs', description:'Horizontal rules only'}, {label:'Grid', description:'Lines around every cell'}]}]});
    } else if (/plan/i.test(text)) {
      await ask('ExitPlanMode', {plan:'## Plan\n\n1. Shorten the abstract\n2. Add units to `tab:periods`\n3. Compile and check the log'});
    } else {
      out({type:'stream_event', event:{type:'message_start', message:{id:'m1'}}});
      out({type:'stream_event', event:{type:'content_block_start', content_block:{type:'thinking'}}});
      out({type:'stream_event', event:{type:'content_block_delta', delta:{type:'thinking_delta', thinking:'The abstract is in main.tex.'}}});
      out({type:'stream_event', event:{type:'content_block_stop'}});
      await say('m2', 'I will make the abstract **shorter**. First I look at the file:');
      const f = process.cwd() + '/main.tex';
      out({type:'assistant', message:{id:'m3', content:[{type:'tool_use', id:'t1', name:'Read', input:{file_path:f}}]}});
      out({type:'user', message:{content:[{type:'tool_result', tool_use_id:'t1', content:'     1\t\\documentclass[11pt,a4paper]{article}\n     2\t\\input{preamble}'}]}});
      const inp = {file_path:f, old_string:'  We measure the period and the damping of a simple pendulum and compare\n  both with the linear model.', new_string:'  We compare the period and the damping of a pendulum with the linear model.'};
      out({type:'assistant', message:{id:'m4', content:[{type:'tool_use', id:'t2', name:'Edit', input:inp}]}});
      out({type:'user', message:{content:[{type:'tool_result', tool_use_id:'t2', content:'The file has been updated.'}]}});
      await say('m5', 'Done. What changed:\n\n- one sentence instead of two\n- the number `\\SI{2}{\\percent}` stays\n\n```latex\nWe compare the period and the damping of a pendulum with the linear model.\n```\n\nShall I run a check?');
      const cmd = {command:'latexmk -pdf -interaction=nonstopmode main.tex', description:'Compile the document'};
      out({type:'assistant', message:{id:'m6', content:[{type:'tool_use', id:'t3', name:'Bash', input:cmd}]}});
      await ask('Bash', cmd, {permission_suggestions:[{type:'addRules', rules:[{toolName:'Bash', ruleContent:'latexmk:*'}], behavior:'allow', destination:'session'}]});
    }
    out({type:'result', subtype:'success', is_error:false, result:''});
  }
  process.stdin.on('data', d => { buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); let m; try { m = JSON.parse(l); } catch(e) { continue; }
    if (m.type === 'control_request') out({type:'control_response', response:{subtype:'success', request_id:m.request_id, response:m.request.subtype === 'initialize' ? {models:[{value:'default', displayName:'Default (recommended)', description:'Best for most tasks'}, {value:'opus', displayName:'Opus', description:''}, {value:'sonnet', displayName:'Sonnet', description:''}, {value:'haiku', displayName:'Haiku', description:''}], commands:[{name:'compact', description:'Clear history but keep a summary', argumentHint:'[instructions]'}, {name:'context', description:'Show context usage'}, {name:'review', description:'Review the changes'}]} : {}}});
    else if (m.type === 'control_response') wait.get(m.response.request_id)?.();
    else if (m.type === 'user') turn(typeof m.message.content === 'string' ? m.message.content : m.message.content.filter(c => c.type === 'text').map(c => c.text).join(' ')); } });
  process.stdin.on('end', () => process.exit(0));
} else {
  const w = Math.max(20, (process.stdout.columns || 60) - 2), c = '\x1b[38;5;173m', r = '\x1b[0m', g = '\x1b[90m';
  const row = s => c + '│' + r + ' ' + s.padEnd(w - 3) + c + '│' + r;
  console.log([c + '╭' + '─'.repeat(w - 2) + '╮' + r, row('✻ Stand-in for Claude Code'), row(''), row('cwd: ' + require('path').basename(process.cwd())), c + '╰' + '─'.repeat(w - 2) + '╯' + r, '', g + ' (static screen for reference screenshots)' + r, ''].join('\n'));
  process.stdout.write('> ');
  process.stdin.setRawMode?.(true); process.stdin.on('data', d => { if (d.includes(3)) process.exit(0); process.stdout.write(String(d).replace(/\x1b\[20[01]~/g, '').replace(/\r/g, '\r\n> ')); });
}
