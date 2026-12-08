'use strict'

const or = window.openremote

const TEMPLATES = {
  review:
    'Review the current diff for correctness bugs, security edges, and missing test coverage. Cite exact file paths and line numbers.',
  bugfix:
    'Reproduce the issue first, identify the root cause before editing, apply the minimal fix, and add a regression test.',
  tests:
    'Write focused unit tests covering happy paths, invalid inputs, and boundary conditions for the recent changes.',
}

or.composer.onClick(async ({ input, composer }) => {
  if (input !== 'quick-insert') return
  await or.composer.setState('quick-insert', { state: 'busy', label: 'Inserting' }, { composer })
  try {
    const { values } = await or.settings.get()
    const body = TEMPLATES[values.default_template] || TEMPLATES.review
    const prefix = values.custom_prefix ? `${values.custom_prefix}\n\n` : ''
    await or.composer.insert(`${prefix}${body}`, { composer })
  } catch (err) {
    await or.ui.toast(err.message || String(err))
  } finally {
    await or.composer.setState('quick-insert', { state: 'idle' }, { composer })
  }
})
