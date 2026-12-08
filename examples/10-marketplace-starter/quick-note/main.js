'use strict'
const or = window.openremote
or.composer.onClick(async ({ input, composer }) => {
  if (input !== 'stamp') return
  const stamp = new Date().toISOString().slice(0, 16).replace('T', ' ')
  await or.composer.insert(`[${stamp} UTC] `, { composer })
  await or.composer.setState('stamp', { state: 'idle' }, { composer })
})
