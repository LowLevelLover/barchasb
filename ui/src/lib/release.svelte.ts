// The newest release on GitHub, if it is another program than this one.

import { newerRelease, openReleasePage } from './backend';
import { files } from './files.svelte';

class Release {
  /** Its version. Not set while there is nothing newer. */
  newer = $state<string | null>(null);

  async check() {
    this.newer = await newerRelease();
  }

  openPage() {
    return files.run(openReleasePage);
  }
}

export const release = new Release();
