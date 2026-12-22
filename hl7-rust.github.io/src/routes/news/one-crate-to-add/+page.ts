import type { PageLoad } from './$types';
import { postBySlug } from '#lib/data/news.js';

export const load: PageLoad = () => ({ title: postBySlug('one-crate-to-add').title });
