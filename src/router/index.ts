import { createRouter, createWebHashHistory } from 'vue-router';
import HomeView from '../views/HomeView.vue';
import LibraryView from '../views/LibraryView.vue';

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', component: HomeView, meta: { bare: true } },
    { path: '/recent', component: LibraryView, meta: { title: '最近播放' } },
            { path: '/liked', redirect: { path: '/', query: { panel: 'liked' } } },
    { path: '/settings', redirect: { path: '/', query: { panel: 'settings' } } },
    { path: '/platform', redirect: to => ({ path: '/', query: { ...to.query, panel: 'platform' } }) },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
});
