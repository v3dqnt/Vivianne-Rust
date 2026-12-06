// Something is working. The turn is drawn as a few pictures: the renderer cannot rotate an element. When the system
// asks for things to hold still, the same mark stands.
import { useEffect, useState } from 'react'
import loader from './icons/loader.svg' with { type: 'text' }
import { useLook } from './theme'

const STEPS = 8

export function Spinner({ color, size = 12 }: { color: string; size?: number }) {
  const [at, setAt] = useState(0)
  const still = useLook().reducedMotion
  useEffect(() => {
    if (still) return
    const timer = setInterval(() => setAt(now => (now + 1) % STEPS), 100)
    return () => clearInterval(timer)
  }, [still])
  const turned = loader.replaceAll('currentColor', '#000').replace(/(<svg[^>]*>)([\s\S]*)(<\/svg>)/, `$1<g transform="rotate(${(at * 360) / STEPS} 12 12)">$2</g>$3`)
  return (
    <div role="status" aria-label="Working" style={{ display: 'flex', flexShrink: 0 }}>
      <svg source={turned} style={{ width: size, height: size, color }} />
    </div>
  )
}
