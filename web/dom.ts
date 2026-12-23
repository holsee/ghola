export type Packet = Float32Array<ArrayBuffer> & {
  gap?: number
  baseline?: number
  opening?: number
}
type Controls = {
  video: HTMLVideoElement
  progress: HTMLProgressElement
  '.backdrop': HTMLImageElement
  '#percent': HTMLOutputElement
  '#source': HTMLElementTagNameMap['img']
  '#pilot': HTMLElementTagNameMap['button']
  '#file': HTMLElementTagNameMap['input']
  '#photo': HTMLElementTagNameMap['button']
  '#camera': HTMLElementTagNameMap['button']
  '#fit': HTMLElementTagNameMap['button']
  '#precision': HTMLElementTagNameMap['button']
  '#undoFit': HTMLElementTagNameMap['button']
  '#saveFit': HTMLElementTagNameMap['button']
  '#loadFit': HTMLElementTagNameMap['button']
  '#deleteFit': HTMLElementTagNameMap['button']
  '#reopen': HTMLElementTagNameMap['button']
  '#amount': HTMLElementTagNameMap['input']
  '#play': HTMLElementTagNameMap['button']
  '#quality': HTMLElementTagNameMap['select']
  '#onlyA': HTMLElementTagNameMap['button']
  '#both': HTMLElementTagNameMap['button']
  '#onlyB': HTMLElementTagNameMap['button']
  '#keep': HTMLElementTagNameMap['button']
  '#revert': HTMLElementTagNameMap['button']
  '#discard': HTMLElementTagNameMap['button']
  '#save': HTMLElementTagNameMap['button']
  '#forget': HTMLElementTagNameMap['button']
  '#overlay': HTMLElementTagNameMap['button']
  '#wire': HTMLElementTagNameMap['button']
  '#transparent': HTMLElementTagNameMap['button']
  '#opacity': HTMLElementTagNameMap['input']
  '#reset': HTMLElementTagNameMap['button']
  '#alpha': HTMLElementTagNameMap['input']
  '#freeze': HTMLElementTagNameMap['button']
  '#auto': HTMLElementTagNameMap['button']
  '#angle': HTMLElementTagNameMap['input']
  '#out': HTMLElementTagNameMap['button']
  '#in': HTMLElementTagNameMap['button']
  '#inspectFit': HTMLElementTagNameMap['dialog']
  '#checkAngle': HTMLElementTagNameMap['select']
  '#previewAlpha': HTMLElementTagNameMap['input']
  '#discardFit': HTMLElementTagNameMap['button']
  '#acceptFit': HTMLElementTagNameMap['button']
  '#guide': HTMLElementTagNameMap['dialog']
  '#autoBegin': HTMLElementTagNameMap['button']
  '#begin': HTMLElementTagNameMap['button']
  '#demo': HTMLElementTagNameMap['button']
  '#restore': HTMLElementTagNameMap['button']
  '#remove': HTMLElementTagNameMap['button']
  '#feed': HTMLElementTagNameMap['video']
  '#skip': HTMLElementTagNameMap['button']
  '#retry': HTMLElementTagNameMap['button']
  '#cancel': HTMLElementTagNameMap['button']
  '#pilotDialog': HTMLElementTagNameMap['dialog']
  '#inspectFit tbody': HTMLTableSectionElement
}
export function $<S extends string>(selector: S) {
  const element = document.querySelector(selector)
  if (!element) throw Error('Missing ' + selector)
  return element as S extends keyof Controls ? Controls[S] : HTMLElement
}
