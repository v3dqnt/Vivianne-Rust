// Something is working. The turn is drawn as a few pictures: the renderer cannot rotate an element.
import { useEffect, useState } from 'react'
import loader from './icons/loader.svg' with { type: 'text' }

const STEPS = 8

export function Spinner({ color, size = 12 }: { color: string; size?: number }) {
  const [at, setAt] = useState(0)
  useEffect(() => {
    const timer = setInterval(() => setAt(now => (now + 1) % STEPS), 100)
    return () => clearInterval(timer)
  }, [])
  const turned = loader.replaceAll('currentColor', '#000').replace(/(<svg[^>]*>)([\s\S]*)(<\/svg>)/, `$1<g transform="rotate(${(at * 360) / STEPS} 12 12)">$2</g>$3`)
  return (
    <div role="status" aria-label="Working" style={{ display: 'flex', flexShrink: 0 }}>
      <svg source={turned} style={{ width: size, height: size, color }} />
    </div>
  )
}
