from pathlib import Path

root = Path('C:/github/synth')
(root / 'vendor/grok/scripts/invoke.ps1').write_text('''# Shared typed adapter: select the returned resource field and encoder explicitly.
& (Join-Path $PSScriptRoot '..\\..\\..\\scripts\\invoke-asset.ps1') @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
''')
for name in ('vendor/grok/config.toml', 'vendor/grok/mcp.toml'):
    path = root / name
    text = path.read_text().replace('target-studio', 'target-gap-review')
    if '[mcp_servers.synth.env]' not in text:
        text += "\n[mcp_servers.synth.env]\nSYNTH_INPUT_ROOT = 'C:\\github'\nSYNTH_OUTPUT_ROOT = 'C:\\github\\synth\\production'\n"
    path.write_text(text)
path = root / 'vendor/grok/README.md'
text = path.read_text().replace('target-studio', 'target-gap-review')
text = text.replace('Those files are already written from this vendor copy.',
                    'Merge only the Synth server entry, preserving unrelated project settings.')
text += '''
## Typed calls and retained inputs

The invocation helper now delegates to `scripts/invoke-asset.ps1`. It never guesses
return types from a namespace. Select `-ResultField container_10d` for an assembly,
or `-Encode rgba` for an RGBA image. Use `-Source FILE.vibe` for multiple operations
and `-InputManifest FILE.json` for an array of `{key,kind,path}` retained inputs.
`-Preview` generates native review images. Inspect the current `synth_operation_contracts`
MCP tool before choosing a recipe. Output filenames are unique and create-only.

The local MCP input/output roots are explicit in both configuration templates.
Actual client discovery and output inspection are required after registration.
'''
path.write_text(text)
