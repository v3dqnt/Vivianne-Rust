const show = ({ shared, connected }) => {
  document.getElementById('title').textContent = connected ? 'Connected to Vivianne' : 'Vivianne is not open'
  document.getElementById('share').textContent = shared ? 'Stop sharing this tab' : 'Share this tab'
}
chrome.runtime.sendMessage('look').then(show)
document.getElementById('share').onclick = () => chrome.runtime.sendMessage('toggle').then(show)
