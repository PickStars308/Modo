import { createRouter, createWebHashHistory } from 'vue-router';
import HomeView from '../views/HomeView.vue';
import LibraryView from '../views/LibraryView.vue';

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', component: HomeView, meta: { bare: true } },
    { path: '/recent', component: LibraryView, meta: { title: '最近播放' } },
    // 「我喜欢」不是一个独立页面：播放队列、红心状态和音质都挂在首页，
    // 独立页面拿不到播放能力，所以直接回首页打开虚拟歌单。
    { path: '/liked', redirect: { path: '/', query: { panel: 'liked' } } },
    { path: '/settings', redirect: { path: '/', query: { panel: 'settings' } } },
    { path: '/platform', redirect: to => ({ path: '/', query: { ...to.query, panel: 'platform' } }) },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
});
