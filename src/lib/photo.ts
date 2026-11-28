export const photoTypes = ['image/png', 'image/jpeg', 'image/webp'];
export const photoMaxFileBytes = 5 * 1024 * 1024;
export const photoOutputSize = 256;
const photoQuality = 0.88;

export type PhotoFileError = 'photo.error_type' | 'photo.error_size' | 'photo.error_unreadable';

export function checkPhotoFile(file: File): PhotoFileError | null {
  if (!photoTypes.includes(file.type)) return 'photo.error_type';
  if (file.size > photoMaxFileBytes) return 'photo.error_size';
  return null;
}

export function loadImage(file: File): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const image = new Image();
    image.onload = () => {
      if (image.naturalWidth > 0 && image.naturalHeight > 0) {
        resolve(image);
        return;
      }
      URL.revokeObjectURL(url);
      reject(new Error('empty image'));
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error('unreadable image'));
    };
    image.src = url;
  });
}

export function releaseImage(image: HTMLImageElement) {
  URL.revokeObjectURL(image.src);
}

export interface CropArea {
  x: number;
  y: number;
  size: number;
}

export function renderPhoto(image: HTMLImageElement, area: CropArea): string {
  const canvas = document.createElement('canvas');
  canvas.width = photoOutputSize;
  canvas.height = photoOutputSize;
  const context = canvas.getContext('2d');
  if (!context) throw new Error('no canvas');
  context.fillStyle = '#ffffff';
  context.fillRect(0, 0, photoOutputSize, photoOutputSize);
  context.imageSmoothingQuality = 'high';
  context.drawImage(image, area.x, area.y, area.size, area.size, 0, 0, photoOutputSize, photoOutputSize);
  return canvas.toDataURL('image/jpeg', photoQuality);
}

export function photoBytes(dataUrl: string | null): number[] | null {
  if (!dataUrl) return null;
  const binary = atob(dataUrl.slice(dataUrl.indexOf(',') + 1));
  return Array.from(binary, (char) => char.charCodeAt(0));
}
